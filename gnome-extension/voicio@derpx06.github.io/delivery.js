// Pure delivery decisions for the Voicio extension (no GNOME imports, so node can test them).

// Where the finished text goes. `moved`: the focused window changed since dictation began.
// `imFocus`: a text field has input-method focus now. `sensitive`: that field is a password/PIN.
// 'skip' = nothing to do or already delivered; 'im' = commit through the input method;
// 'keys' = virtual keyboard / paste (only when focus never moved); 'clipboard' = copy and tell the user.
export function route({text, delivered, moved, imFocus, sensitive}) {
    if (!text || delivered)
        return 'skip';
    if (imFocus && sensitive)
        return 'clipboard';
    if (moved)
        return imFocus ? 'im' : 'clipboard';
    return imFocus ? 'im' : 'keys';
}

// Key symbols for every character, or null if any has no key: typing must not start and then fail
// halfway, because the fallback would type the whole text again on top of the typed part.
export function keyvals(text, resolve) {
    const out = [];
    for (const ch of text) {
        const keyval = resolve(ch);
        if (!keyval)
            return null;
        out.push(keyval);
    }
    return out;
}
