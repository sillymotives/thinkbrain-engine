// Evidence-only deterministic factoring of the pinned Errata route table.
// The existing runtime adapter does the actual visibility and grammar resolution.
export function factorErrataAliases(world, flat) {
    // This is a bounded fixture conversion, not a runtime grammar inference system.
    const forms = [
        ["take", "take {item}"],
        ["drop", "drop {item}"],
        ["inspect_item", "inspect {item}"],
        ["inspect_scenery", "inspect {target}"],
        ["inspect_scenery", "look at {target}"],
        ["speak", "speak {person}"],
        ["speak", "talk to {person}"],
        ["xref", "xref {a} {b}"],
        ["xref", "cross-reference {a} with {b}"],
    ];
    if (flat.schema_version !== "thinkbrain-text-exp-0" || flat.world_id !== world.world_id ||
        flat.routes.length > 1024) throw Error("unexpected flat sidecar");
    const entityKind = new Map(world.entities.map(e => [e.id, e.kind]));
    const actions = new Map(world.actions.map(a => [a.id, a]));
    const selected = new Set(forms.map(([id]) => id));
    const nouns = new Map();
    const routes = [];
    const patterns = forms.map(([action_id, template]) => ({template, action_id}));
    function kindOf(action, slot) {
        const p = actions.get(action)?.params?.[slot];
        const kind = typeof p === "string" ? p : p?.kind;
        if (!kind) throw Error("unknown parameter " + action + "/" + slot);
        return kind;
    }
    function noun(phrase, entity, action, slot) {
        if (!phrase || phrase.includes("{") || phrase.includes("}") ||
            entityKind.get(entity) !== kindOf(action, slot))
            throw Error("invalid noun binding " + action + "/" + slot);
        nouns.set(JSON.stringify([phrase, entity]), {phrase, entity});
    }
    for (const route of flat.routes) {
        const {phrase, action_id, bindings = {}} = route;
        if (!selected.has(action_id)) {
            routes.push(route);
            continue;
        }
        if (Object.keys(route).some(k => !["phrase", "action_id", "bindings"].includes(k)))
            throw Error("cannot factor route with extra visibility or fields");
        if (action_id === "xref") {
            const match = /^(?:xref (\S+) (\S+)|cross-reference (\S+) with (\S+))$/.exec(phrase);
            if (!match || Object.keys(bindings).length !== 2)
                throw Error("unsupported source xref: " + phrase);
            noun(match[1] ?? match[3], bindings.a, action_id, "a");
            noun(match[2] ?? match[4], bindings.b, action_id, "b");
        } else {
            const form = forms.find(([id, t]) => id === action_id &&
                phrase.startsWith(t.slice(0, t.indexOf("{"))));
            if (!form || Object.keys(bindings).length !== 1)
                throw Error("unsupported source unary route: " + phrase);
            const slot = form[1].match(/\{(\w+)\}/)[1];
            noun(phrase.slice(form[1].indexOf("{")), bindings[slot], action_id, slot);
        }
    }
    const lexicon = [...nouns.values()];
    const key = r => JSON.stringify([r.phrase, r.action_id,
        Object.entries(r.bindings ?? {}).sort(), (r.requires_visible ?? []).slice().sort()]);
    const expected = new Set(flat.routes.map(key));
    const expanded = new Set(routes.map(key));
    let expansions = 0;
    // Enumerate this small source fixture only; reject any missing or additional typed route.
    for (const {template, action_id} of patterns) {
        const slots = [...template.matchAll(/\{(\w+)\}/g)].map(m => m[1]);
        const candidates = slots.map(slot => lexicon.filter(n =>
            entityKind.get(n.entity) === kindOf(action_id, slot)));
        for (const a of candidates[0]) {
            for (const b of slots.length === 2 ? candidates[1] : [null]) {
                if (++expansions > flat.routes.length) throw Error("expansion exceeds source routes");
                const bindings = {[slots[0]]: a.entity};
                let phrase = template.replace("{" + slots[0] + "}", a.phrase);
                if (b) {
                    bindings[slots[1]] = b.entity;
                    phrase = phrase.replace("{" + slots[1] + "}", b.phrase);
                }
                const k = key({phrase, action_id, bindings});
                if (!expected.has(k)) throw Error("new route not in flat oracle: " + k);
                expanded.add(k);
            }
        }
    }
    if (expanded.size !== expected.size || [...expected].some(k => !expanded.has(k)))
        throw Error("factored sidecar lost source routes");
    return {schema_version: "thinkbrain-text-exp-1", world_id: flat.world_id,
        routes, lexicon, patterns};
}
