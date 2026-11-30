//! Génère les données de démonstration de l'interface à partir du simulateur, en passant
//! par le même enregistreur que l'application.
//!
//! `cargo run -p q3-core --example export_demo -- ui/src/lib/demo/demo-data.json`

use q3_core::recorder::{LapRecorder, RecorderConfig};
use q3_core::sim::{DriverModel, SimSession};
use serde_json::json;
use time::{Duration, OffsetDateTime};

fn run(driver: DriverModel, laps: i32, start: OffsetDateTime) -> Vec<q3_core::LapRecord> {
    let mut sim = SimSession::new(driver, laps);
    let mut rec = LapRecorder::new(RecorderConfig::default());
    let mut out = Vec::new();
    let mut i = 0u64;
    while !sim.finished() && i < 60 * 60 * 40 {
        if let Some(mut l) = rec.feed(&sim.step()) {
            l.recorded_at = start + Duration::milliseconds((i * 1000 / 60) as i64);
            out.push(l);
        }
        i += 1;
    }
    out
}

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "demo-data.json".into());
    let t0 = OffsetDateTime::now_utc().replace_nanosecond(0).unwrap() - Duration::hours(30);
    let drivers = [
        ("00000000-0000-4000-8000-000000000001", "Marceau", DriverModel::a(), t0),
        ("00000000-0000-4000-8000-000000000002", "Ami", DriverModel::b(), t0 + Duration::hours(20)),
    ];
    let mut laps = Vec::new();
    let mut telemetry = serde_json::Map::new();
    for (id, _, model, start) in drivers.iter() {
        let mut recs = run(model.clone(), 9, *start);
        let mut m2 = model.clone();
        m2.seed += 100;
        recs.extend(run(m2, 6, *start + Duration::hours(5)));
        // Télémétrie conservée pour les trois meilleurs tours valides (taille du fichier).
        let mut best: Vec<_> = recs.iter().filter(|l| l.counts()).collect();
        best.sort_by_key(|l| l.lap_time_ms);
        let keep: Vec<_> = best.iter().take(3).map(|l| l.id).collect();
        for l in &recs {
            let has = keep.contains(&l.id) && l.telemetry.is_some();
            if has {
                telemetry.insert(l.id.to_string(), serde_json::to_value(l.telemetry.as_ref().unwrap()).unwrap());
            }
            let mut v = serde_json::to_value(l).unwrap();
            v["driver_id"] = json!(id);
            v["has_telemetry"] = json!(has);
            laps.push(v);
            eprintln!(
                "{id:.8} tour {:>2} {:?} {:>7} ms valide={} {:?}",
                l.lap_number, l.kind, l.lap_time_ms, l.valid, l.sectors_ms
            );
        }
    }
    let doc = json!({
        "generated_at": OffsetDateTime::now_utc().format(&time::format_description::well_known::Rfc3339).unwrap(),
        "drivers": drivers.iter().map(|(id, p, _, _)| json!({"id": id, "pseudo": p})).collect::<Vec<_>>(),
        "laps": laps,
        "telemetry": telemetry,
    });
    std::fs::write(&path, serde_json::to_string(&doc).unwrap()).unwrap();
    eprintln!("écrit : {path}");
}
