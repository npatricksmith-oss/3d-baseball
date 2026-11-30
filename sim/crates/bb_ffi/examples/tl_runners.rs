//! Diagnostic: a saved or exported timeline's runners (agents without the fielder bit), sampled
//! through the same call the client uses. `-- <file.timeline> [dt]`
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let bytes = std::fs::read(&a[0]).expect("read timeline");
    let dt: f32 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(0.1);
    let mut info = unsafe { std::mem::zeroed::<bb_ffi::BbPlayInfo>() };
    unsafe { bb_ffi::bb_timeline_info(bytes.as_ptr(), bytes.len(), &mut info) };
    println!("play {} duration {:.2}", info.play_index, info.duration_s);
    let mut t = -1.4f32;
    while t <= info.duration_s.min(8.0) {
        let mut f = unsafe { std::mem::zeroed::<bb_ffi::BbFrame>() };
        unsafe { bb_ffi::bb_timeline_sample(bytes.as_ptr(), bytes.len(), t, &mut f) };
        let rs: Vec<String> = f.actors[..f.n_actors as usize]
            .iter()
            .filter(|x| x.agent & 0x80 == 0)
            .map(|x| format!("{:#x}({:.2},{:.2})", x.agent, x.pos[0], x.pos[1]))
            .collect();
        println!("t {t:5.2} {}", rs.join(" "));
        t += dt;
    }
}
