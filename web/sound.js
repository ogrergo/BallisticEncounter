// Plugin des sons du jeu : tout est fabriqué ici avec Web Audio, sans aucun
// fichier. Appelé depuis crates/client/src/sound.rs, qui décide quoi jouer.
//
// Contre la cacophonie : trois niveaux de volume seulement, un nombre limité
// de voix par son, les petits sons sautés quand il y en a déjà beaucoup, et
// un archer touché qui baisse tout le reste un instant.
(function () {
    var decoder = new TextDecoder();
    // Volume de chaque niveau : fond, moyen, fort.
    var LEVEL = [0, 0.45, 0.55, 0.75];
    // Au-delà de ce nombre de sons à la fois, on ne garde que les forts.
    var CROWD = 6;

    // --- Synthèse --------------------------------------------------------
    var noiseBuffer = null;
    function noise(c) {
        if (!noiseBuffer || noiseBuffer.sampleRate !== c.sampleRate) {
            noiseBuffer = c.createBuffer(1, c.sampleRate * 2, c.sampleRate);
            var d = noiseBuffer.getChannelData(0);
            for (var i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
        }
        var s = c.createBufferSource();
        s.buffer = noiseBuffer;
        s.loop = true;
        return s;
    }

    function R(a, b) { return a + Math.random() * (b - a); }

    // Monte jusqu'à `v`, puis s'éteint au bout de `d` secondes.
    function envelope(c, t, d, v, attack) {
        var g = c.createGain();
        g.gain.setValueAtTime(0.0001, t);
        g.gain.linearRampToValueAtTime(v, t + Math.min(attack, d * 0.5));
        g.gain.exponentialRampToValueAtTime(0.0001, t + d);
        return g;
    }

    // Bruit filtré, de la fréquence f0 à f1.
    function N(c, o, t, d, type, f0, f1, q, v, attack) {
        var s = noise(c);
        var f = c.createBiquadFilter();
        f.type = type;
        f.Q.value = q;
        f.frequency.setValueAtTime(f0, t);
        f.frequency.exponentialRampToValueAtTime(f1, t + d);
        s.connect(f).connect(envelope(c, t, d, v, attack || 0.005)).connect(o);
        s.start(t, Math.random());
        s.stop(t + d + 0.02);
    }

    // Note, de la fréquence f0 à f1.
    function O(c, o, t, d, wave, f0, f1, v, attack) {
        var s = c.createOscillator();
        s.type = wave;
        s.frequency.setValueAtTime(f0, t);
        s.frequency.exponentialRampToValueAtTime(f1, t + d);
        s.connect(envelope(c, t, d, v, attack || 0.004)).connect(o);
        s.start(t);
        s.stop(t + d + 0.02);
    }

    // Plusieurs souffles qui se recouvrent.
    function swell(c, o, t, d, type, f, q, v, k) {
        var part = d / (k + 1);
        for (var i = 0; i < k; i++) {
            N(c, o, t + part * i, part * 2.2, type, f * R(0.8, 1.2), f * R(0.8, 1.25), q, v * R(0.6, 1), part);
        }
    }

    // --- Sons brefs ------------------------------------------------------
    // nom : [niveau, voix à la fois, durée (s), fabrique(c, sortie, t, ton)]
    var SOUNDS = {
        // Un craquement à la fois : le jeu en demande d'autres si l'arc se tend.
        corde: [1, 3, 0.12, function (c, o, t, k) {
            N(c, o, t, 0.06, "bandpass", 500 + 600 * k, 650 + 700 * k, 9, 0.6);
            O(c, o, t, 0.12, "triangle", 95 + 70 * k, 100 + 75 * k, 0.16, 0.03);
        }],
        tir: [2, 1, 0.35, function (c, o, t) {
            O(c, o, t, 0.22, "triangle", 330, 120, 0.5);
            O(c, o, t, 0.1, "square", 180, 90, 0.12);
            N(c, o, t + 0.02, 0.32, "bandpass", 2600, 700, 1.2, 0.45, 0.02);
        }],
        shotgun: [2, 1, 0.5, function (c, o, t) {
            for (var i = 0; i < 5; i++) {
                O(c, o, t + i * 0.022, 0.16, "triangle", 360 - i * 22, 120, 0.32);
                N(c, o, t + 0.02 + i * 0.03, 0.34, "bandpass", 2900 - i * 250, 700, 1.4, 0.3, 0.02);
            }
        }],
        siffle: [2, 1, 0.5, function (c, o, t) {
            N(c, o, t, 0.5, "bandpass", 3400, 900, 5, 0.9, 0.22);
        }],
        sol: [2, 2, 0.45, function (c, o, t) {
            O(c, o, t, 0.12, "sine", 170, 60, 0.8);
            N(c, o, t, 0.07, "lowpass", 1400, 300, 0.7, 0.6);
            for (var i = 0; i < 9; i++) O(c, o, t + 0.05 + i * 0.043, 0.05, "triangle", 250 - i * 4, 215, 0.26 * Math.exp(-i * 0.33));
        }],
        bois: [2, 2, 0.4, function (c, o, t) {
            O(c, o, t, 0.09, "triangle", 420, 190, 0.8);
            O(c, o, t, 0.05, "square", 900, 500, 0.16);
            N(c, o, t, 0.05, "bandpass", 1500, 700, 2, 0.7);
            for (var i = 0; i < 7; i++) O(c, o, t + 0.05 + i * 0.045, 0.05, "triangle", 330, 290, 0.2 * Math.exp(-i * 0.4));
        }],
        pierre: [2, 2, 0.2, function (c, o, t) {
            [[2350, 0.16], [3720, 0.1], [5230, 0.07]].forEach(function (p) {
                O(c, o, t, p[1], "sine", p[0], p[0] * 0.985, 0.24, 0.001);
            });
            N(c, o, t, 0.05, "highpass", 2500, 3500, 0.7, 0.5, 0.001);
            O(c, o, t + 0.11, 0.06, "sine", 2500, 2450, 0.1, 0.001);
        }],
        // Un gros jouet en bois ou en caoutchouc qui cogne : sourd et rond.
        cogne: [2, 2, 0.35, function (c, o, t) {
            O(c, o, t, 0.3, "sine", 120, 46, 0.9);
            O(c, o, t, 0.08, "triangle", 260, 130, 0.35);
            N(c, o, t, 0.09, "lowpass", 700, 200, 0.7, 0.6);
        }],
        muret: [3, 1, 1.4, function (c, o, t) {
            N(c, o, t, 0.5, "lowpass", 900, 180, 0.8, 0.8);
            for (var i = 0; i < 15; i++) {
                var q = t + 0.05 + i * i * 0.0058 + R(0, 0.05);
                O(c, o, q, 0.09, "triangle", R(150, 360), R(80, 140), 0.38, 0.002);
                N(c, o, q, 0.05, "bandpass", R(900, 2400), 900, 2, 0.35, 0.002);
            }
            N(c, o, t + 0.5, 1, "highpass", 1800, 900, 0.5, 0.07, 0.3);
        }],
        plouf: [2, 2, 0.6, function (c, o, t) {
            N(c, o, t, 0.28, "bandpass", 900, 380, 0.9, 0.9, 0.01);
            O(c, o, t + 0.05, 0.2, "sine", 190, 520, 0.55, 0.03);
            for (var i = 0; i < 6; i++) O(c, o, t + 0.22 + i * 0.07 + R(0, 0.03), 0.06, "sine", R(600, 900), R(1100, 1700), 0.14 * (1 - i * 0.12), 0.01);
        }],
        touche: [3, 1, 0.4, function (c, o, t) {
            O(c, o, t, 0.18, "sine", 210, 70, 0.9);
            N(c, o, t, 0.08, "lowpass", 1800, 500, 1, 0.7);
            O(c, o, t + 0.08, 0.28, "triangle", 520, 250, 0.28, 0.02);
        }],
        boum: [3, 1, 1.2, function (c, o, t) {
            O(c, o, t, 0.5, "sine", 130, 32, 1);
            N(c, o, t, 0.55, "lowpass", 2600, 160, 0.7, 0.9);
            N(c, o, t + 0.28, 0.9, "bandpass", 300, 1300, 0.8, 0.7, 0.16);
        }],
        boing: [2, 1, 0.2, function (c, o, t, bounces) {
            var k = 1 + Math.min(Math.max(bounces - 1, 0), 6) * 0.18;
            O(c, o, t, 0.1, "sine", 180 * k, 480 * k, 0.6, 0.005);
            O(c, o, t + 0.09, 0.22, "sine", 480 * k, 260 * k, 0.4, 0.01);
        }],
        teleport: [2, 1, 0.9, function (c, o, t) {
            for (var i = 0; i < 9; i++) O(c, o, t + i * 0.05, 0.16, "sine", 500 * Math.pow(1.19, i), 560 * Math.pow(1.19, i), 0.18, 0.02);
            N(c, o, t, 0.5, "bandpass", 900, 5200, 3, 0.35, 0.3);
            O(c, o, t + 0.52, 0.35, "triangle", 1320, 1310, 0.2);
        }],
        envol: [1, 1, 0.9, function (c, o, t) {
            for (var i = 0; i < 16; i++) N(c, o, t + i * 0.05 + R(0, 0.02), 0.05, "bandpass", R(700, 1300), 500, 1.4, 0.55 * (1 - i / 18), 0.015);
        }],
        couic: [2, 1, 1.05, function (c, o, t) {
            O(c, o, t, 0.13, "square", 1500, 2500, 0.1, 0.01);
            O(c, o, t + 0.12, 0.2, "square", 2300, 850, 0.09, 0.01);
            N(c, o, t + 0.95, 0.09, "lowpass", 700, 200, 0.8, 0.9);
            O(c, o, t + 0.95, 0.1, "sine", 130, 60, 0.6);
        }],
        pouic: [2, 1, 0.65, function (c, o, t) {
            O(c, o, t, 0.09, "sine", 900, 1500, 0.4, 0.01);
            O(c, o, t + 0.08, 0.13, "sine", 1500, 650, 0.35, 0.01);
            N(c, o, t + 0.55, 0.08, "lowpass", 600, 200, 0.8, 0.8);
        }],
        allume: [2, 1, 0.6, function (c, o, t) {
            N(c, o, t, 0.45, "bandpass", 350, 1700, 0.8, 0.9, 0.13);
            N(c, o, t + 0.2, 0.4, "lowpass", 900, 300, 0.6, 0.5, 0.05);
        }],
        manche: [2, 1, 1, function (c, o, t) {
            [392, 587].forEach(function (f, i) {
                O(c, o, t + i * 0.2, 0.8, "triangle", f, f, 0.35, 0.01);
                O(c, o, t + i * 0.2, 0.5, "sine", f * 2, f * 2, 0.12, 0.01);
            });
        }],
        victoire: [3, 1, 1.8, function (c, o, t) {
            [392, 494, 587, 784].forEach(function (f, i) {
                O(c, o, t + i * 0.15, i === 3 ? 1.3 : 0.4, "triangle", f, f, 0.34, 0.01);
                O(c, o, t + i * 0.15, i === 3 ? 1 : 0.3, "sine", f * 2, f * 2, 0.12, 0.01);
            });
            O(c, o, t + 0.45, 1.3, "triangle", 494, 494, 0.18, 0.01);
        }],
    };

    // --- Sons qui durent -------------------------------------------------
    // Des morceaux qui s'enchaînent tant que le jeu les demande :
    // nom : [niveau, silence avant le premier, intervalle min, max, fabrique]
    // Dans l'ordre des paramètres de sound_ambience.
    var LOOPS = [
        ["feuilles", 1, 1, 6, 9, function (c, o, t) {
            swell(c, o, t, 2.6, "highpass", 3600, 0.4, 0.13, 5);
            for (var i = 0; i < 26; i++) N(c, o, t + R(0, 2.4), 0.04, "bandpass", R(3500, 7000), 5000, 2, 0.12);
        }],
        ["oiseaux", 1, 1, 6, 15, function (c, o, t) {
            var q = t;
            [[3100, 3900], [3700, 3000], [3300, 4200], [3300, 4200], [2900, 3400]].forEach(function (f) {
                O(c, o, q, 0.11, "sine", f[0], f[1], 0.16, 0.02);
                q += R(0.13, 0.2);
            });
            for (var i = 0; i < 3; i++) O(c, o, t + 1.3 + i * 0.12, 0.08, "sine", 2500, 2200, 0.08, 0.02);
        }],
        ["feu", 1, 0, 2.8, 2.9, function (c, o, t) {
            swell(c, o, t, 3, "lowpass", 420, 0.5, 0.35, 3);
            for (var i = 0; i < 46; i++) N(c, o, t + R(0, 3), R(0.008, 0.03), "bandpass", R(1200, 4800), 1500, 2.5, R(0.15, 0.7), 0.001);
        }],
        ["trou", 2, 0, 1.4, 1.5, function (c, o, t) {
            O(c, o, t, 1.8, "sawtooth", 58, 42, 0.3, 0.4);
            O(c, o, t, 1.8, "sine", 87, 49, 0.5, 0.5);
            for (var i = 0; i < 5; i++) N(c, o, t + i * 0.33, 0.42, "bandpass", 1500, 180, 4, 0.5, 0.3);
        }],
    ].map(function (l) {
        return { level: l[1], wait: l[2], min: l[3], max: l[4], make: l[5], gain: null, next: 0, on: 0 };
    });

    // --- Mélange ---------------------------------------------------------
    var ctx = null;
    // Tous les sons sauf l'archer touché, qui les baisse un instant.
    var bus = null;
    var master = null;
    // Fin de chaque son bref en cours, par nom.
    var voices = {};

    var muted = false;
    try { muted = window.localStorage.getItem("ballistic_muted") === "1"; } catch (e) {}

    function start() {
        var Context = window.AudioContext || window.webkitAudioContext;
        if (!Context) return;
        if (!ctx) {
            ctx = new Context();
            var squeeze = ctx.createDynamicsCompressor();
            master = ctx.createGain();
            master.gain.value = muted ? 0 : 1;
            bus = ctx.createGain();
            bus.connect(master);
            master.connect(squeeze).connect(ctx.destination);
        }
        if (ctx.state !== "running" && !document.hidden) ctx.resume().catch(function () {});
    }
    // Le navigateur n'accepte de jouer du son qu'après un geste du joueur.
    ["pointerdown", "pointerup", "touchend", "keydown"].forEach(function (e) {
        window.addEventListener(e, start, true);
    });
    // Onglet caché ou téléphone en veille : silence.
    document.addEventListener("visibilitychange", function () {
        if (!ctx) return;
        if (document.hidden) ctx.suspend().catch(function () {});
        else start();
    });

    function ready() { return ctx && ctx.state === "running" && !muted; }

    function play(name, pan, tone) {
        var s = SOUNDS[name];
        if (!s || !ready()) return;
        var now = ctx.currentTime;
        var busy = 0;
        for (var n in voices) {
            voices[n] = voices[n].filter(function (end) { return end > now; });
            busy += voices[n].length;
        }
        var mine = voices[name] || (voices[name] = []);
        if (mine.length >= s[1] || (busy >= CROWD && s[0] < 3)) return;
        mine.push(now + s[2]);
        var g = ctx.createGain();
        g.gain.value = LEVEL[s[0]];
        var out = g;
        if (ctx.createStereoPanner) {
            out = ctx.createStereoPanner();
            out.pan.value = pan;
            g.connect(out);
        }
        out.connect(name === "touche" ? master : bus);
        s[3](ctx, g, now + 0.01, tone);
        if (name === "touche") {
            bus.gain.cancelScheduledValues(now);
            bus.gain.setTargetAtTime(0.35, now, 0.02);
            bus.gain.setTargetAtTime(1, now + 0.35, 0.2);
        }
        setTimeout(function () { out.disconnect(); }, (s[2] + 1.5) * 1000);
    }

    function ambience(levels) {
        if (!ready()) return;
        var now = ctx.currentTime;
        LOOPS.forEach(function (l, i) {
            var on = levels[i];
            if (!l.gain) {
                if (on <= 0) return;
                l.gain = ctx.createGain();
                l.gain.gain.value = 0;
                l.gain.connect(bus);
            }
            if (on !== l.on) {
                if (l.on === 0) l.next = Math.max(l.next, now + l.wait * R(1, 3));
                l.gain.gain.cancelScheduledValues(now);
                l.gain.gain.setTargetAtTime(on * LEVEL[l.level], now, 0.25);
                l.on = on;
            }
            if (on > 0 && now >= l.next - 0.1) {
                var t = Math.max(now, l.next);
                l.make(ctx, l.gain, t);
                l.next = t + R(l.min, l.max);
            }
        });
    }

    miniquad_add_plugin({
        name: "ballistic_sound",
        version: 2,
        register_plugin: function (importObject) {
            importObject.env.sound_play = function (ptr, len, pan, tone) {
                play(decoder.decode(new Uint8Array(wasm_memory.buffer, ptr, len)), pan, tone);
            };
            importObject.env.sound_ambience = function (leaves, birds, fire, hole) {
                ambience([leaves, birds, fire, hole]);
            };
            importObject.env.sound_muted = function () { return muted ? 1 : 0; };
            importObject.env.sound_set_muted = function (on) {
                muted = !!on;
                try { window.localStorage.setItem("ballistic_muted", muted ? "1" : "0"); } catch (e) {}
                if (master) master.gain.setTargetAtTime(muted ? 0 : 1, ctx.currentTime, 0.03);
            };
        },
    });
})();
