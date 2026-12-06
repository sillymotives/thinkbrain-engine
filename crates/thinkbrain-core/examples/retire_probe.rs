//! Retirement dry-run: for every exp-0 core fixture, what changes if it is migrated to exp-1 and
//! compiled under sparse persistence? Prints TSV. Experimental evidence; not a tool.
use std::time::Instant;
use thinkbrain_core::{Limits, Session, compile_world_bytes_with_limits};

fn wide() -> Limits {
    Limits {
        max_entities: 100_000,
        max_source_bytes: 64 * 1024 * 1024,
        max_json_nodes: 5_000_000,
        ..Limits::default()
    }
}

fn main() {
    println!("fixture\tstatus\td0_eq_d1\tobs_eq\tdense0_B\tdense1_B\tsparse1_B\tsparse_refusal");
    for path in std::env::args().skip(1) {
        let raw = std::fs::read_to_string(&path).unwrap();
        let v: serde_json::Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(_) => continue,
        };
        if v["schema_version"] != "thinkbrain-core-exp-0" {
            continue;
        }
        let name = path.rsplit('/').next().unwrap();
        let c0 = match compile_world_bytes_with_limits(raw.as_bytes(), wide()) {
            Ok(c) => c,
            Err(e) => {
                println!("{name}\texp0-compile-fail {:?}", e.diagnostics.first());
                continue;
            }
        };
        let d0 = c0.world_digest().to_owned();
        let mut v1 = v.clone();
        v1["schema_version"] = serde_json::json!("thinkbrain-core-exp-1");
        let raw1 = v1.to_string();
        let c1 = compile_world_bytes_with_limits(raw1.as_bytes(), wide());
        let (status, d_eq, obs_eq, dense1) = match c1 {
            Ok(c1) => {
                let s0 = Session::new(c0.clone(), 1);
                let s1 = Session::new(c1.clone(), 1);
                let o0 = format!("{:?}", s0.observe().map(|o| format!("{o:?}")));
                let o1 = format!("{:?}", s1.observe().map(|o| format!("{o:?}")));
                (
                    "exp1-ok",
                    (d0 == c1.world_digest()).to_string(),
                    (o0 == o1).to_string(),
                    s1.export_snapshot_json().unwrap().len(),
                )
            }
            Err(e) => {
                println!("{name}\texp1-compile-fail {:?}", e.diagnostics.first());
                continue;
            }
        };
        let dense0 = Session::new(c0, 1).export_snapshot_json().unwrap().len();
        let t = Instant::now();
        let sp = compile_world_bytes_with_limits(raw1.as_bytes(), wide().with_sparse_snapshots());
        let _ = t;
        match sp {
            Ok(c) => {
                let n = Session::new(c, 1).export_snapshot_json().unwrap().len();
                println!("{name}\t{status}\t{d_eq}\t{obs_eq}\t{dense0}\t{dense1}\t{n}\t-");
            }
            Err(e) => println!(
                "{name}\t{status}\t{d_eq}\t{obs_eq}\t{dense0}\t{dense1}\t-\t{:?}",
                e.diagnostics.first().map(|d| d.message.clone())
            ),
        }
    }
}
