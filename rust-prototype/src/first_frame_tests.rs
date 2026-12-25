//! A material of the game's own has a render pipeline the engine builds only when it is first drawn, and nothing of it is drawn until then: a pond
//! stood as an empty pit, and a versus shot opened on a black frame. Each one says here how no frame shows that; a new one has to say it too.

const COVERED: &[(&str, &str)] = &[
    ("LgExt", "the load's fade waits for the place's meshes"),
    ("VersusMaterial", "drawn all along in a battle, at no size until its shot"),
    ("StartMaterial", "drawn unseen from the start"),
    ("MosaicMaterial", "drawn unseen from the start"),
    ("DarkMaterial", "drawn unseen for its first frames"),
    ("FeedbackMaterial", "its camera clears to nothing, so the scene shows through"),
    ("SliceMaterial", "laid over a picture that stays drawn"),
    ("GrayMaterial", "laid over a picture that stays drawn"),
    ("WeatherMaterial", "laid over a scene that stays drawn"),
    ("LitFrom", "laid over a scene that stays drawn"),
    ("TwoColour", "laid over a scene that stays drawn"),
    ("Glow", "laid over a scene that stays drawn"),
    ("Bend", "laid over a scene that stays drawn"),
];

#[test]
fn every_material_of_our_own_says_how_its_first_frame_is_covered() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src");
    let mut found = std::collections::BTreeSet::new();
    let mut folders = vec![folder];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                for line in std::fs::read_to_string(&path).unwrap().lines() {
                    for of in ["impl Material for ", "impl UiMaterial for ", "impl MaterialExtension for "] {
                        if let Some(rest) = line.strip_prefix(of) {
                            found.insert(rest.split([' ', '{', '<']).next().unwrap().to_owned());
                        }
                    }
                }
            }
        }
    }
    let said: std::collections::BTreeSet<String> = COVERED.iter().map(|(name, _)| (*name).to_owned()).collect();
    assert_eq!(found, said);
}
