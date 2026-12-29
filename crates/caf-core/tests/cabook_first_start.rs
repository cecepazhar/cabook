//! On a first start several commands open the empty database at once. None may fail.

use std::sync::{Arc, Barrier};

#[test]
fn a_first_start_survives_many_openers() {
    let key = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    for round in 0..10 {
        let dir = std::env::temp_dir().join(format!("cabook-first-{}-{round}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let together = Arc::new(Barrier::new(6));
        let openers: Vec<_> = (0..6)
            .map(|_| {
                let (dir, together) = (dir.clone(), Arc::clone(&together));
                std::thread::spawn(move || {
                    together.wait();
                    let mut conn = caf_core::db::open_encrypted(&dir, key)?;
                    caf_core::cabook::migrate(&mut conn)
                })
            })
            .collect();
        for opener in openers {
            let result = opener.join().unwrap();
            assert!(result.is_ok(), "round {round}: {result:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
