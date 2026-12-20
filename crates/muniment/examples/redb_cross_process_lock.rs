use std::env;
use std::path::PathBuf;
use std::process::Command;

const TABLE: ::redb::TableDefinition<&str, &[u8]> = ::redb::TableDefinition::new("muniment");

fn main() {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("child") => child(PathBuf::from(args.next().expect("child needs a path arg"))),
        _ => parent(),
    }
}

fn child(path: PathBuf) {
    match ::redb::Database::open(&path) {
        Ok(_db) => println!("CHILD: Database::open SUCCEEDED (lock was not held, or not cross-process)"),
        Err(e) => println!("CHILD: Database::open FAILED: {e}"),
    }
}

fn parent() {
    let path = env::temp_dir().join(format!(
        "muniment_cross_process_lock_{}.redb",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);

    let db = ::redb::Database::create(&path).expect("parent create");
    {
        let txn = db.begin_write().expect("parent begin_write");
        txn.open_table(TABLE).expect("parent open_table");
        txn.commit().expect("parent commit");
    }

    println!("PARENT: holding an open Database handle on {path:?}");
    let exe = env::current_exe().expect("current_exe");

    let status = Command::new(&exe)
        .arg("child")
        .arg(&path)
        .status()
        .expect("spawn first child");
    println!("PARENT: first child (spawned while the parent's handle is open) exited {status}");

    drop(db);
    println!("PARENT: dropped its handle (releases the Windows LockFile)");

    let status = Command::new(&exe)
        .arg("child")
        .arg(&path)
        .status()
        .expect("spawn second child");
    println!("PARENT: second child (spawned after release) exited {status}");

    let _ = std::fs::remove_file(&path);
}
