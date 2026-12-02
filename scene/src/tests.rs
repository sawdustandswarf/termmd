use super::*;

/// A library of two parts.
#[derive(Debug)]
struct Lib;

impl Library for Lib {
    fn version(&self) -> String {
        "test-1".into()
    }
    fn params(&self, key: &str) -> Option<Vec<String>> {
        let p: &[&str] = match key {
            "box" => &["length", "width", "height"],
            "hinge" => &["length", "key"],
            _ => return None,
        };
        Some(p.iter().map(|s| s.to_string()).collect())
    }
}

fn scenes() -> Scenes {
    Scenes::new(Some(Box::new(Lib)))
}

/// Applies each request, panicking on a refusal.
fn run(s: &mut Scenes, bodies: &[&str]) -> Vec<Outcome> {
    bodies.iter().map(|b| s.apply(&parse(b).unwrap().verb).unwrap_or_else(|e| panic!("{b}: {e}"))).collect()
}

fn refused(s: &mut Scenes, body: &str) -> Code {
    match parse(body) {
        Err(e) => e.code,
        Ok(r) => s.apply(&r.verb).expect_err(body).code,
    }
}

#[test]
fn parses_a_put() {
    let r = parse("put;space=cad1;id=Box1;def=hinge;at=10,0,5;normal=0,0.707,0.707;spin=0;length=60;key='FFS;tag=a1")
        .unwrap();
    assert_eq!(r.tag.as_deref(), Some("a1"));
    let Verb::Put { space, id, def, placement, values, look } = r.verb else { panic!() };
    assert_eq!((space.as_str(), id.as_str(), def.as_str()), ("cad1", "Box1", "hinge"));
    assert_eq!(placement.at, Some([10.0, 0.0, 5.0]));
    assert_eq!(placement.normal, Some([0.0, 0.707, 0.707]));
    assert_eq!(placement.spin, Some(0.0));
    assert_eq!(values, vec![("length".into(), Value::Number(60.0)), ("key".into(), Value::Text("FFS".into()))]);
    assert_eq!(look, Look::default());
}

#[test]
fn keys_split_on_spaces_too_and_the_last_wins() {
    let r = parse("move space=s id=a at=1,2,3;at=4,5,6").unwrap();
    let Verb::Move { placement, .. } = r.verb else { panic!() };
    assert_eq!(placement.at, Some([4.0, 5.0, 6.0]));
}

#[test]
fn bad_fields() {
    for body in [
        "put;space=s;id=a;def=box;at=1,2", // two numbers
        "put;space=s;id=a;def=box;at=1,2,inf",
        "put;space=s;id=a;def=box;length=NaN",
        "put;space=s;id=a;def=box;colour=#12345",
        "put;space=s;id=a;def=box;hide=2",
        "put;space=s;id=a;def=box;turns=w90",
        "camera;space=s;fov=200",
        "camera;space=s;up=0,0,0",
        "track;space=s;id=t;target=a.at.w;keys=0:0",
        "track;space=s;id=t;target=a.length;keys=1:0,0:1",
        "track;space=s;id=t;target=a.length;keys=0:0;ease=bouncy",
        "seek;space=s;t=-1",
        "play;space=s;speed=0",
    ] {
        assert_eq!(parse(body).map(|_| ()).unwrap_err().code, Code::BadValue, "{body}");
    }
    assert_eq!(parse("put;space=s;id=a;def=box;turns=x90;spin=3").unwrap_err().code, Code::BadPlacement);
    assert_eq!(parse("put;space=s;id=a;def=box;normal=0,0,0").unwrap_err().code, Code::BadPlacement);
    assert_eq!(parse("put;space=s;id=a;def=box;at=1,2,3;space=s;tag=x;m=1").unwrap_err().code, Code::BadValue);
    assert_eq!(parse("explode;space=s").unwrap_err().code, Code::UnknownVerb);
    assert_eq!(parse("put;space=s;id=;def=box").unwrap_err().code, Code::BadValue);
    assert_eq!(parse(&format!("put;space=s;id={};def=box", "x".repeat(65))).unwrap_err().code, Code::BadValue);
    // A bare key is a value of 1; a space splits fields.
    let Verb::Put { values, .. } = parse("put;space=s;id=a;def=box;key='a b").unwrap().verb else { panic!() };
    assert_eq!(values, vec![("key".into(), Value::Text("a".into())), ("b".into(), Value::Number(1.0))]);
    assert_eq!(parse("put;space=s;id=a;def=box;key='a!").unwrap_err().code, Code::BadValue);
}

#[test]
fn targets() {
    let t = |s: &str| match parse(&format!("track;space=s;id=t;target={s};keys=0:0")).unwrap().verb {
        Verb::Track { track, .. } => track.target,
        _ => panic!(),
    };
    assert_eq!(t("Box1.length"), Target::Value { id: "Box1".into(), name: "length".into() });
    assert_eq!(t("a.b.at.z"), Target::At { id: "a.b".into(), axis: 2 });
    assert_eq!(t("lid.turns.2"), Target::Turn { id: "lid".into(), n: 1 });
    assert_eq!(t("lid.spin"), Target::Spin { id: "lid".into() });
    assert_eq!(t("camera.eye.y"), Target::CameraEye(1));
    assert_eq!(t("camera.fov"), Target::CameraFov);
    assert!(parse("track;space=s;id=t;target=lid.turns.0;keys=0:0").is_err());
    assert!(parse("track;space=s;id=t;target=camera.spin;keys=0:0").is_err());
}

#[test]
fn a_scene_start_to_finish() {
    let mut s = scenes();
    run(
        &mut s,
        &[
            "open;space=demo;w=50;h=16;events=pick",
            "put;space=demo;id=Box1;def=box;length=60;width=40;height=20",
            "put;space=demo;id=Hinge;def=hinge;at=0,40,20;normal=0,1,0",
            "camera;space=demo;fit",
        ],
    );
    let space = &s.spaces["demo"];
    assert_eq!(space.place, vec!["w=50".to_owned(), "h=16".to_owned()]);
    assert!(space.pick_events);
    assert_eq!(space.objects.len(), 2);
    assert_eq!(space.objects["Hinge"].orient, Orient::Normal { normal: [0.0, 1.0, 0.0], spin: 0.0 });
    assert_eq!(space.revision, 4);

    // A spin alone keeps the normal; turns replace it.
    run(&mut s, &["move;space=demo;id=Hinge;spin=30"]);
    assert_eq!(s.spaces["demo"].objects["Hinge"].orient, Orient::Normal { normal: [0.0, 1.0, 0.0], spin: 30.0 });
    run(&mut s, &["move;space=demo;id=Hinge;turns=x90,z-45"]);
    let turns = vec![Turn { axis: Axis::X, angle: 90.0 }, Turn { axis: Axis::Z, angle: -45.0 }];
    assert_eq!(s.spaces["demo"].objects["Hinge"].orient, Orient::Turns(turns));

    // set merges values and keeps the rest.
    run(&mut s, &["set;space=demo;id=Box1;length=80;colour=#ff000080"]);
    let b = &s.spaces["demo"].objects["Box1"];
    assert_eq!(b.values["length"], Value::Number(80.0));
    assert_eq!(b.values["width"], Value::Number(40.0));
    assert_eq!(b.colour, Some([255, 0, 0, 128]));

    run(&mut s, &["clear;space=demo"]);
    assert!(s.spaces["demo"].objects.is_empty());
    assert_eq!(run(&mut s, &["close;space=demo"]), vec![Outcome::Closed("demo".into())]);
    assert!(s.spaces.is_empty());
}

#[test]
fn refusals_change_nothing() {
    let mut s = scenes();
    assert_eq!(refused(&mut s, "put;space=nope;id=a;def=box"), Code::UnknownSpace);
    run(&mut s, &["open;space=s", "put;space=s;id=a;def=box"]);
    assert_eq!(refused(&mut s, "put;space=s;id=b;def=sprocket"), Code::UnknownDef);
    assert_eq!(refused(&mut s, "put;space=s;id=b;def=box;teeth=3"), Code::UnknownValue);
    assert_eq!(refused(&mut s, "set;space=s;id=a;teeth=3"), Code::UnknownValue);
    assert_eq!(refused(&mut s, "set;space=s;id=zz;length=3"), Code::UnknownId);
    assert_eq!(refused(&mut s, "move;space=s;id=a;parent=zz"), Code::UnknownId);
    assert_eq!(refused(&mut s, "put;space=s;id=g;def=group;length=1"), Code::UnknownValue);
    let before = s.spaces["s"].clone();
    assert_eq!(refused(&mut s, "remove;space=s;id=zz"), Code::UnknownId);
    assert_eq!(s.spaces["s"], before);
}

#[test]
fn parents() {
    let mut s = scenes();
    run(
        &mut s,
        &[
            "open;space=s",
            "put;space=s;id=hinge;def=group;at=0,40,20",
            "put;space=s;id=lid;def=box;parent=hinge",
            "put;space=s;id=knob;def=box;parent=lid",
            "put;space=s;id=base;def=box",
            "track;space=s;id=t;target=knob.at.z;keys=0:0,1:5",
        ],
    );
    // A parent can't be placed in its own child.
    assert_eq!(refused(&mut s, "move;space=s;id=hinge;parent=knob"), Code::Cycle);
    assert_eq!(refused(&mut s, "move;space=s;id=hinge;parent=hinge"), Code::Cycle);
    // Removing the hinge takes the lid, the knob and the knob's track.
    run(&mut s, &["remove;space=s;id=hinge"]);
    let space = &s.spaces["s"];
    assert_eq!(space.objects.keys().collect::<Vec<_>>(), vec!["base"]);
    assert!(space.tracks.is_empty());

    // At most 32 deep.
    run(&mut s, &["put;space=s;id=p0;def=group"]);
    for i in 1..32 {
        run(&mut s, &[&format!("put;space=s;id=p{i};def=group;parent=p{}", i - 1)]);
    }
    assert_eq!(refused(&mut s, "put;space=s;id=p32;def=group;parent=p31"), Code::Limit);
}

#[test]
fn definitions_in_chunks() {
    let mut s = scenes();
    run(&mut s, &["open;space=s"]);
    // `{"kind": "recipe"}` in base64, in three chunks.
    let b64 = "eyJraW5kIjogInJlY2lwZSJ9";
    let (a, rest) = b64.split_at(8);
    let (b, c) = rest.split_at(8);
    let outs = run(
        &mut s,
        &[
            &format!("def;space=s;name=lid_run;m=1;{a}"),
            &format!("def;space=s;name=lid_run;m=1;{b}"),
            &format!("def;space=s;name=lid_run;{c}"),
        ],
    );
    assert_eq!(outs, vec![Outcome::Nothing, Outcome::Nothing, Outcome::Changed("s".into())]);
    assert_eq!(s.spaces["s"].defs["lid_run"], br#"{"kind": "recipe"}"#);
    // Its values wait on `.prim`: any are taken.
    run(&mut s, &["put;space=s;id=r;def=lid_run;run=300;key='FFS"]);
    // Padding is kept, as the last field.
    run(&mut s, &["def;space=s;name=pad;QUJD=="]);
    assert_eq!(s.spaces["s"].defs["pad"], b"ABC");
    // A built-in part's name is refused; so is what isn't base64.
    assert_eq!(refused(&mut s, "def;space=s;name=box;QUJD"), Code::BadDefinition);
    assert_eq!(refused(&mut s, "def;space=s;name=bad;QU!D"), Code::BadDefinition);
    assert_eq!(refused(&mut s, &format!("def;space=s;name=big;m=1;{}", "A".repeat(MAX_CHUNK + 4))), Code::Limit);
}

#[test]
fn tracks_play_from_the_clock() {
    let mut s = scenes();
    run(
        &mut s,
        &[
            "open;space=s",
            "put;space=s;id=lid;def=box;normal=0,0,1",
            "track;space=s;id=open;target=lid.spin;keys=0:0,2:110;ease=linear;loop=bounce",
            "track;space=s;id=grow;target=lid.length;keys=0:10,1:20;ease=step",
        ],
    );
    assert_eq!(s.tick(1.0), Vec::<String>::new(), "tracks start paused");
    run(&mut s, &["play;space=s;track=open"]);
    s.tick(1.0);
    let spin = |s: &Scenes| s.spaces["s"].current(&Target::Spin { id: "lid".into() }).unwrap();
    assert!((spin(&s) - 55.0).abs() < 1e-9);
    s.tick(2.0); // 3 s: bouncing back, at 1 s from the end
    assert!((spin(&s) - 55.0).abs() < 1e-9);
    run(&mut s, &["pause;space=s", "seek;space=s;t=2"]);
    assert!((spin(&s) - 110.0).abs() < 1e-9);
    // Seeking moves paused tracks too: the step track holds its last key.
    assert_eq!(s.spaces["s"].objects["lid"].values["length"], Value::Number(20.0));
    // A turn's angle can't be driven on a part placed by a normal.
    assert_eq!(refused(&mut s, "track;space=s;id=t;target=lid.turns.1;keys=0:0"), Code::BadPlacement);
    assert_eq!(refused(&mut s, "play;space=s;track=nope"), Code::UnknownId);
}

#[test]
fn easing_and_loops() {
    let track = |ease, looping| Track {
        id: "t".into(),
        target: Target::CameraFov,
        keys: vec![(0.0, 0.0), (2.0, 10.0)],
        ease,
        looping,
    };
    let t = track(Ease::Linear, Loop::Once);
    assert_eq!((t.sample(-1.0), t.sample(1.0), t.sample(5.0)), (0.0, 5.0, 10.0));
    let t = track(Ease::Linear, Loop::Repeat);
    assert_eq!(t.sample(3.0), 5.0);
    let t = track(Ease::Smooth, Loop::Once);
    assert!(t.sample(0.5) < 2.5 && t.sample(1.0) == 5.0);
    let t = track(Ease::Step, Loop::Bounce);
    assert_eq!((t.sample(1.0), t.sample(3.0)), (0.0, 0.0));
}

#[test]
fn queries() {
    let mut s = scenes();
    assert_eq!(run(&mut s, &["?"]), vec![Outcome::Answer("ok;v=0;lib=test-1".into())]);
    assert_eq!(run(&mut s, &["?;def=box"]), vec![Outcome::Answer("ok;def=box;params=length,width,height".into())]);
    assert_eq!(refused(&mut s, "?;def=sprocket"), Code::UnknownDef);
    let mut bare = Scenes::default();
    assert_eq!(run(&mut bare, &["?"]), vec![Outcome::Answer("ok;v=0;lib=none".into())]);
    // Without a library any part is taken: what draws checks it.
    run(&mut bare, &["open;space=s", "put;space=s;id=a;def=sprocket;teeth=12"]);
}

#[test]
fn limits() {
    let mut s = scenes();
    for i in 0..MAX_SPACES {
        run(&mut s, &[&format!("open;space=s{i}")]);
    }
    assert_eq!(refused(&mut s, "open;space=one_more"), Code::Limit);
    // Opening one that exists moves its pane.
    run(&mut s, &["open;space=s0;at=3"]);
    for i in 0..MAX_OBJECTS {
        run(&mut s, &[&format!("put;space=s0;id=o{i};def=group")]);
    }
    assert_eq!(refused(&mut s, "put;space=s0;id=one_more;def=group"), Code::Limit);
    run(&mut s, &["put;space=s0;id=o0;def=box"]); // replacing is fine
}

#[test]
fn replies() {
    assert_eq!(reply::ok(Some("a1")), "\x1b]7701;3d;ok;tag=a1\x1b\\");
    assert_eq!(reply::ok(None), "\x1b]7701;3d;ok\x1b\\");
    let e = Error::at(Code::UnknownId, "Box1", "no object Box1".into());
    assert_eq!(reply::error(Some("t"), &e), "\x1b]7701;3d;error;tag=t;code=unknown-id;id=Box1\x1b\\");
    assert_eq!(
        reply::pick("cad1", "lid_run", "edge_1/S", [1.5, 0.0, -2.0], 1).unwrap(),
        "\x1b]7701;3d;pick;space=cad1;id=lid_run;part=edge_1/S;at=1.5,0,-2;button=1\x1b\\"
    );
    // Nothing but a name is sent back: a bad one sends nothing.
    assert_eq!(reply::pick("x\x1b", "a", "", [0.0; 3], 1), None);
    assert_eq!(Error::at(Code::UnknownId, "a\rb", String::new()).id, None);
    assert!(reply::camera("s", &Camera::default()).unwrap().contains("eye=1,-1.5,1"));
}
