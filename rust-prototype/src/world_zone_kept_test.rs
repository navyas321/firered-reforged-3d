//! BUG-24511ded: the kept store of a made world's files emptied itself whole at 64, so the files of the zones round the player were
//! parsed again on a crossing's frame.
use super::kept_json;

#[test]
fn a_full_kept_store_lets_its_oldest_file_go_and_holds_the_others() {
    let dir = crate::TestPath::new(format!("kept-full-{}", crate::test_run_id()));
    std::fs::create_dir_all(&*dir).unwrap();
    let files: Vec<_> = (0..65).map(|i| dir.join(format!("z{i}.json"))).collect();
    for file in &files {
        std::fs::write(file, r#"{"water": 1}"#).unwrap();
    }
    let read: Vec<_> = files[..64].iter().map(|f| kept_json(f).unwrap()).collect();
    kept_json(&files[64]).unwrap();      // one more than it holds
    assert!(std::sync::Arc::ptr_eq(&read[63], &kept_json(&files[63]).unwrap()), "the file read last was let go with all the others");
}
