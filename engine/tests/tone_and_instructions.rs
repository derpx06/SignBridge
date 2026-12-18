//! Model-free proof that the Tone buttons and "Custom instructions" change the typed text.
use voicio_engine::{cleanup::rules, style::{CleanupStyle, Styling}};

fn out(raw: &str, tone: Styling, instructions: &str) -> String {
    rules(raw, &CleanupStyle { styling: tone, ..Default::default() }.with_instructions(instructions))
}

#[test]
fn custom_instructions_change_the_text() {
    let raw = "i love the colour of the logo we should organise a call with sam";
    let cases: &[(&str, &str, &str)] = &[
        ("Use British spelling.", raw, "colour"),
        ("Use American spelling.", raw, "color"),
        ("Never use exclamation marks.", "that is great!", "That is great"),
        ("Product names: Voicio, Parakeet.", "we ship voicio with parakeet", "Voicio with Parakeet"),
    ];
    for (ins, text, want) in cases {
        let got = out(text, Styling::SemiFormal, ins);
        println!("{ins:40} -> {got}");
        assert!(got.contains(want), "{ins}: {got}");
    }
    assert!(!out("that is great!", Styling::SemiFormal, "Never use exclamation marks.").contains('!'));
    let email = out("hi dana the draft looks good thanks", Styling::SemiFormal, "Sign emails as Manas.");
    println!("sign-off -> {email}");
}

#[test]
fn tone_changes_contractions_and_slang() {
    let raw = "i dont think we are gonna make it and its kinda urgent";
    let casual = out(raw, Styling::Casual, "");
    let formal = out(raw, Styling::Formal, "");
    println!("casual: {casual}\nformal: {formal}");
    assert_ne!(casual, formal);
    assert!(casual.contains("gonna") && formal.contains("going to") && formal.contains("do not"));
    assert!(casual.contains("it's") , "its -> it's: {casual}");
}
