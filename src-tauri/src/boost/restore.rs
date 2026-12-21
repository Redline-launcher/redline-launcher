//! Restoring machine-wide state from a `BoostSnapshot`.
//!
//! Restores are idempotent and best-effort: a throttled PID is only touched
//! again when it still belongs to the same executable (PIDs get reused), and
//! a failing power-plan restore is reported, never fatal.

use crate::boost::snapshot::{clear_active, load_active, BoostSnapshot, ThrottleRecord};
use crate::db::Db;
use serde::Serialize;

/// Side-effecting operations the restore needs. Implemented by the live app
/// and by mocks in tests.
pub trait RestoreEnv {
    /// Lowercase exe name currently owning `pid`, or `None` if it is gone.
    fn current_exe_name(&self, pid: u32) -> Option<String>;
    fn restore_priority(&self, pid: u32, class: u32) -> bool;
    fn set_power_plan(&self, guid: &str) -> bool;
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct RestoreReport {
    pub throttles_restored: usize,
    pub throttles_skipped: usize,
    pub power_plan_restored: Option<bool>,
}

/// True only when the PID still belongs to the same executable, ignoring
/// ASCII case.
pub fn should_restore(record: &ThrottleRecord, current_name: Option<&str>) -> bool {
    matches!(current_name, Some(name) if name.eq_ignore_ascii_case(&record.name))
}

/// Restores every recorded process priority whose PID still holds the same
/// exe name, then the previous power plan (if one was recorded).
pub fn apply_restore(snapshot: &BoostSnapshot, env: &dyn RestoreEnv) -> RestoreReport {
    let mut report = RestoreReport::default();
    for record in &snapshot.throttled {
        let current = env.current_exe_name(record.pid);
        if should_restore(record, current.as_deref())
            && env.restore_priority(record.pid, record.previous)
        {
            report.throttles_restored += 1;
        } else {
            report.throttles_skipped += 1;
        }
    }
    if let Some(guid) = &snapshot.previous_power_guid {
        report.power_plan_restored = Some(env.set_power_plan(guid));
    }
    report
}

/// Loads `boost.active`, applies the restore, clears the snapshot, and
/// returns the report. `Ok(None)` when there was no snapshot.
pub fn recover_with(db: &Db, env: &dyn RestoreEnv) -> anyhow::Result<Option<RestoreReport>> {
    let snapshot = db.with_conn(|conn| load_active(conn))?;
    let Some(snapshot) = snapshot else {
        return Ok(None);
    };
    let report = apply_restore(&snapshot, env);
    db.with_conn(|conn| clear_active(conn))?;
    Ok(Some(report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boost::snapshot::{save_active, BoostSnapshot, ThrottleRecord};
    use crate::db::Db;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MockEnv {
        names: HashMap<u32, Option<String>>,
        priority_calls: RefCell<Vec<(u32, u32)>>,
        power_calls: RefCell<Vec<String>>,
        priority_ok: bool,
        power_ok: bool,
    }

    impl RestoreEnv for MockEnv {
        fn current_exe_name(&self, pid: u32) -> Option<String> {
            self.names.get(&pid).cloned().flatten()
        }
        fn restore_priority(&self, pid: u32, class: u32) -> bool {
            self.priority_calls.borrow_mut().push((pid, class));
            self.priority_ok
        }
        fn set_power_plan(&self, guid: &str) -> bool {
            self.power_calls.borrow_mut().push(guid.to_string());
            self.power_ok
        }
    }

    fn snapshot(
        throttled: Vec<ThrottleRecord>,
        previous_power_guid: Option<&str>,
    ) -> BoostSnapshot {
        BoostSnapshot {
            game_id: 1,
            started_at: 100,
            previous_power_guid: previous_power_guid.map(|s| s.to_string()),
            game_mode_changed: false,
            throttled,
            gpu_pref_written: false,
        }
    }

    #[test]
    fn should_restore_only_when_name_matches_ignoring_case() {
        let record = ThrottleRecord {
            pid: 10,
            name: "chrome.exe".into(),
            previous: 0x20,
        };
        assert!(should_restore(&record, Some("chrome.exe")));
        assert!(should_restore(&record, Some("CHROME.EXE")));
        assert!(!should_restore(&record, Some("notepad.exe")));
        assert!(!should_restore(&record, None));
    }

    #[test]
    fn skips_priority_when_pid_now_belongs_to_another_exe() {
        let mut env = MockEnv {
            priority_ok: true,
            power_ok: true,
            ..Default::default()
        };
        env.names.insert(10, Some("notepad.exe".into()));
        let snap = snapshot(
            vec![ThrottleRecord {
                pid: 10,
                name: "chrome.exe".into(),
                previous: 0x20,
            }],
            None,
        );
        let report = apply_restore(&snap, &env);
        assert_eq!(report.throttles_restored, 0);
        assert_eq!(report.throttles_skipped, 1);
        assert!(env.priority_calls.borrow().is_empty());
        assert_eq!(report.power_plan_restored, None);
    }

    #[test]
    fn restores_matching_pid_with_previous_priority_class() {
        let mut env = MockEnv {
            priority_ok: true,
            power_ok: true,
            ..Default::default()
        };
        env.names.insert(10, Some("chrome.exe".into()));
        env.names.insert(11, None); // exited process
        let snap = snapshot(
            vec![
                ThrottleRecord {
                    pid: 10,
                    name: "chrome.exe".into(),
                    previous: 0x20,
                },
                ThrottleRecord {
                    pid: 11,
                    name: "spotify.exe".into(),
                    previous: 0x4000,
                },
            ],
            None,
        );
        let report = apply_restore(&snap, &env);
        assert_eq!(report.throttles_restored, 1);
        assert_eq!(report.throttles_skipped, 1);
        assert_eq!(*env.priority_calls.borrow(), vec![(10, 0x20)]);
    }

    #[test]
    fn restores_power_plan_once_when_previous_guid_present() {
        let env = MockEnv {
            priority_ok: true,
            power_ok: true,
            ..Default::default()
        };
        let snap = snapshot(vec![], Some("381b4222-f694-41f0-9685-ff5bb260df2e"));
        let report = apply_restore(&snap, &env);
        assert_eq!(report.power_plan_restored, Some(true));
        assert_eq!(
            *env.power_calls.borrow(),
            vec!["381b4222-f694-41f0-9685-ff5bb260df2e".to_string()]
        );

        // No previous GUID -> no helper call and None in the report.
        let env2 = MockEnv {
            priority_ok: true,
            power_ok: false,
            ..Default::default()
        };
        let report2 = apply_restore(&snapshot(vec![], None), &env2);
        assert_eq!(report2.power_plan_restored, None);
        assert!(env2.power_calls.borrow().is_empty());

        // Helper failure is reported as Some(false).
        let env3 = MockEnv {
            priority_ok: true,
            power_ok: false,
            ..Default::default()
        };
        let report3 = apply_restore(&snapshot(vec![], Some("guid-3")), &env3);
        assert_eq!(report3.power_plan_restored, Some(false));
        assert_eq!(*env3.power_calls.borrow(), vec!["guid-3".to_string()]);
    }

    #[test]
    fn recover_with_applies_and_clears_snapshot() {
        let db = Db::open_in_memory().unwrap();
        let snap = snapshot(
            vec![ThrottleRecord {
                pid: 77,
                name: "chrome.exe".into(),
                previous: 0x20,
            }],
            None,
        );
        db.with_conn(|conn| save_active(conn, &snap)).unwrap();

        let mut env = MockEnv {
            priority_ok: true,
            power_ok: true,
            ..Default::default()
        };
        env.names.insert(77, Some("chrome.exe".into()));

        let first = recover_with(&db, &env).unwrap();
        let report = first.expect("snapshot existed");
        assert_eq!(report.throttles_restored, 1);
        assert_eq!(report.throttles_skipped, 0);
        assert_eq!(*env.priority_calls.borrow(), vec![(77, 0x20)]);

        // The snapshot was cleared, so a second recovery is a no-op.
        let second = recover_with(&db, &env).unwrap();
        assert_eq!(second, None);
        assert_eq!(env.priority_calls.borrow().len(), 1);
        let active = db
            .with_conn(|conn| crate::boost::snapshot::load_active(conn))
            .unwrap();
        assert_eq!(active, None);
    }

    #[test]
    fn recover_with_returns_none_when_no_snapshot() {
        let db = Db::open_in_memory().unwrap();
        let env = MockEnv {
            priority_ok: true,
            power_ok: true,
            ..Default::default()
        };
        assert_eq!(recover_with(&db, &env).unwrap(), None);
        assert!(env.priority_calls.borrow().is_empty());
        assert!(env.power_calls.borrow().is_empty());
    }
}
