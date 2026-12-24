use super::*;
#[test]
fn look() {
    let seed = std::env::var("S").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    let t = std::time::Instant::now();
    let h = History::generate(seed);
    eprintln!("generate {:?}", t.elapsed());
    let b = h.encode();
    eprintln!("encode {:?} {} bytes, people {}, events {}, talks {}", t.elapsed(), b.len(), h.people.len(), h.events.len(), h.talks.len());
    assert_eq!(History::decode(&b).unwrap(), h);
    let mut kinds = std::collections::BTreeMap::new();
    h.events.iter().for_each(|e| *kinds.entry(e.k).or_insert(0) += 1);
    eprintln!("{kinds:?}");
    for s in h.seasons.iter().step_by(9) {
        let men: Vec<(&Person, &Line)> = h.people.iter().flat_map(|p| p.lines.iter().filter(|l| l.0 == s.y).map(move |l| (p, l))).collect();
        let bat = |i: usize| men.iter().filter(|m| !m.0.is_pitcher()).map(|m| m.1.2[i]).max().unwrap();
        let pit = |i: usize| men.iter().filter(|m| m.0.is_pitcher()).map(|m| m.1.2[i]).max().unwrap();
        let avg = men.iter().filter(|m| !m.0.is_pitcher() && m.1.2[1] > 450).map(|m| m.1.2[3] as f64 / m.1.2[1] as f64).fold(0.0, f64::max);
        let la = men.iter().filter(|m| !m.0.is_pitcher()).fold((0.0, 0.0), |a, m| (a.0 + m.1.2[3] as f64, a.1 + m.1.2[1] as f64));
        let era = men.iter().filter(|m| m.0.is_pitcher() && m.1.2[4] > 450).map(|m| m.1.2[7] as f64 * 27.0 / m.1.2[4] as f64).fold(9.0, f64::min);
        let score = men.iter().map(|m| m.1.3).max().unwrap();
        eprintln!("{} clubs {} best {}-{} worst {} | HR {} H {} RBI {} SB {} AVG {:.3} (reg {:.3}) | W {} SV {} K {} ERA {:.2} | score {}", s.y, s.table.len(), s.table[0].1, s.table[0].2, s.table.last().unwrap().1, bat(6), bat(3), bat(7), bat(10), avg, la.0 / la.1, pit(1), pit(3), pit(10), era, score);
    }
    let hall = h.people.iter().filter(|p| p.hall.is_some()).count();
    eprintln!("hall {hall}, open {}", h.people.iter().filter(|p| p.open).count());
    let mut t: Vec<_> = (0..30u8).map(|c| h.titles(c).len()).collect(); t.sort(); eprintln!("titles {t:?}");
    let mut c: Vec<i32> = h.people.iter().filter(|p| !p.lines.is_empty()).map(|p| p.score()).collect(); c.sort_by(|a, b| b.cmp(a));
    eprintln!("career {:?}", [0, 9, 49, 99, 149, 249, 499, 999].map(|i| c[i]));
    for (hit, i) in [(true, 6), (true, 3), (false, 1), (false, 10), (true, 10)] { let mut v: Vec<u32> = h.people.iter().filter(|p| p.is_pitcher() != hit && !p.lines.is_empty()).map(|p| p.total(i)).collect(); v.sort_by(|a, b| b.cmp(a)); eprintln!("{:?}", &v[..12]); }
    let n = h.people.iter().filter(|p| !p.lines.is_empty()).count();
    eprintln!("players {n}, lines {}", h.people.iter().map(|p| p.lines.len()).sum::<usize>());
}

/// Every page that a reader can reach: the text is finished, and every link leads somewhere.
#[test]
fn walk() {
    let from: u64 = std::env::var("S").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    for seed in from..from + 3 {
        let h = History::generate(seed);
        let mut seen = std::collections::BTreeSet::new();
        let mut next = vec!["home", "talks", "hall", "seasons", "clubs", "people", "records", "legends"].into_iter().map(String::from).collect::<Vec<_>>();
        next.extend((FIRST_YEAR..=LAST_YEAR).map(|y| format!("papers{y}")));
        while let Some(k) = next.pop() {
            if !seen.insert(k.clone()) { continue }
            let p = h.page(&k).unwrap_or_else(|| panic!("no page {k}"));
            links(&serde_json::to_value(&p).unwrap(), "", &mut next, &k);
        }
        eprintln!("seed {seed}: {} pages", seen.len());
    }
}

#[test]
fn show() {
    let seed = std::env::var("S").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    let h = History::generate(seed);
    let keys = std::env::var("K").unwrap_or("home".into());
    for k in keys.split(',') {
        let p = if let Some(kind) = k.strip_prefix("k:") { // all papers of a kind
            for (i, e) in h.events.iter().enumerate().filter(|(_, e)| format!("{:?}", e.k) == kind).take(4) { let _ = e; print(&h.page(&format!("papere{i}"))) }
            continue
        } else { h.page(k) };
        print(&p);
    }
}
fn print(p: &Option<pages::Page>) {
    use pages::Block::*;
    let Some(p) = p else { println!("NO PAGE"); return };
    println!("\n======== [{}] {} — {}", p.key, p.kicker, p.title);
    for b in &p.blocks { match b {
        Head { text } => println!("\n## {text}"),
        Text { text } => println!("{}", tell::plain(text)),
        List { items } => for i in items.iter().take(60) { println!("  {:14} {} [{}]", tell::plain(&i.when), tell::plain(&i.text), i.open.as_deref().unwrap_or("")) },
        Table { head, rows, .. } => { println!("  {}", head.join(" | ")); for r in rows.iter().take(14) { println!("  {}", tell::plain(&r.join(" | "))) } }
        Row { items } => println!("  <{}>", items.iter().map(|i| i.1.clone()).collect::<Vec<_>>().join("> <")),
        Paper { paper: q } => { println!("{} | {} | {} | {}\n# {}\n  {}\n  By {}", q.name, q.date, q.price, q.weather, q.head, q.deck, tell::plain(&q.by)); for x in q.body.iter().chain(&q.scores) { println!("  {}", tell::plain(x)) } for s in &q.side { println!("  + {}: {}", s.0, tell::plain(&s.1)) } println!("  AD: {}\n  LETTER: {}", q.ad, q.letter) }
        Interview { talk: t } => { println!("{} ({})\n{}", t.title, t.from, t.scene); for l in &t.lines { println!("  Q {}\n  A {}", tell::plain(&l.0), tell::plain(&l.1)) } }
    } }
}

fn links(v: &serde_json::Value, field: &str, next: &mut Vec<String>, at: &str) {
    match v {
        serde_json::Value::String(s) if field == "open" => next.push(s.clone()),
        serde_json::Value::String(s) => {
            for (i, _) in s.match_indices("[[") {
                next.push(s[i + 2..].split('|').next().unwrap().to_string());
            }
            let t = tell::plain(s);
            assert!(!press::is_unfinished(&t) && !t.contains("[[") && !t.contains("]]"), "{at}: {t}");
        }
        serde_json::Value::Array(a) => a.iter().for_each(|x| links(x, field, next, at)),
        serde_json::Value::Object(o) => o.iter().for_each(|(k, x)| links(x, k, next, at)),
        _ => {}
    }
}
