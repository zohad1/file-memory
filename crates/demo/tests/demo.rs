use demo::Demo;
use serde_json::{Value, json};

fn ask(demo: &mut Demo, name: &str, ask: Value) -> Value {
    let (_, bytes) = demo.answer(name, &ask).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
fn many_power_cuts_in_a_row_lose_nothing() {
    let mut demo = Demo::default();
    let (mut finished, mut steps) = (0, [0; 4]);
    for i in 0..400 {
        let file = json!({ "path": "C:\\a.txt", "text": format!("text {i}") });
        let done = ask(&mut demo, "cut", json!({ "now": i, "files": [file] }));
        let count = |name: &str| done[name].as_u64().unwrap();
        assert!(count("after") >= count("before"), "{done}");
        assert_eq!(count("after"), count("read"));
        if done["finished"] == true {
            finished += 1;
            assert_eq!(count("after"), count("before") + 1, "{done}");
        }
        steps[count("step") as usize] += 1;
    }
    assert!(steps.iter().all(|&count| count > 50), "{steps:?}");
    assert_eq!(finished, 0, "the power always goes before the last step");
}

#[test]
fn an_alarm_tells_when_it_began() {
    let mut demo = Demo::default();
    let files = |text: &str| -> Vec<Value> {
        (0..45)
            .map(|i| json!({ "path": format!("C:\\{i}.txt"), "text": format!("{text}{i}") }))
            .collect()
    };
    ask(
        &mut demo,
        "save",
        json!({ "now": 1000, "files": files("photo") }),
    );
    let done = ask(
        &mut demo,
        "save",
        json!({ "now": 9000, "files": files("?") }),
    );
    assert_eq!(done["alarm"], true);
    let state = ask(&mut demo, "state", json!({}));
    assert_eq!(state["alarms"][0]["since"], 9000);
    assert_eq!(state["alarms"][0]["files"], 45);
    let folder = ask(
        &mut demo,
        "folder",
        json!({ "start": "C:\\", "time": 8999 }),
    );
    assert_eq!(folder.as_array().unwrap().len(), 45);
}
