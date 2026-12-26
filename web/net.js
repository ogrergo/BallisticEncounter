// Plugin réseau du jeu : une WebSocket, messages texte (JSON).
// Elle se rétablit toute seule après une coupure (voir plus bas), même onglet caché.
// Enregistré auprès du chargeur miniquad (gl.js), appelé depuis crates/client/src/net.rs.
(function () {
    var socket = null;
    var inbox = [];
    // 0 : fermé, 1 : connexion en cours, 2 : ouvert, 3 : perdu,
    // 4 : coupé, en train de reprendre sa place dans le salon.
    var state = 0;
    var encoder = new TextEncoder();
    var decoder = new TextDecoder();

    function read(ptr, len) {
        return decoder.decode(new Uint8Array(wasm_memory.buffer, ptr, len));
    }

    // Adresse du serveur : ?server=..., sinon un serveur local quand la page
    // est servie en local, sinon BALLISTIC_SERVER (config.js).
    function serverUrl() {
        var param = new URLSearchParams(window.location.search).get("server");
        if (param) return param;
        var host = window.location.hostname;
        if (host === "localhost" || host === "127.0.0.1") return "ws://" + host + ":9000/ws";
        if (typeof BALLISTIC_SERVER === "string" && BALLISTIC_SERVER) return BALLISTIC_SERVER;
        return "";
    }

    // --- Reprendre sa place après une coupure ----------------------------
    // Le serveur donne une place dans un salon ({code, token}). Elle est
    // retenue pour cette page (sessionStorage, survit à un rechargement) et
    // pour le navigateur (localStorage, si l'onglet est fermé puis rouvert).
    var SEAT_KEY = "ballistic_seat";
    // Au-delà, une page rouverte ne cherche plus à revenir (ms).
    var SEAT_AGE = 15 * 60 * 1000;
    // Le serveur donne signe de vie toutes les 2 s. Sans rien pendant ce
    // temps (ms), la connexion est morte même si le navigateur ne le dit pas.
    var SILENCE = 7000;
    var ALIVE = '{"type":"Alive"}';
    // Un essai de reconnexion toutes les 3 s : un peu plus de deux minutes,
    // le temps que le serveur garde la place.
    var TRIES = 45;
    var RETRY = [200, 1000, 2000, 3000];
    // Un essai qui n'aboutit pas est abandonné après ce temps (ms).
    var TRY_TIME = 8000;

    var url = "";
    var seat = null;
    var savedAt = 0;
    // Reconnexion en cours : comment on se présente (Claim), essais faits et
    // permis, prochain essai prévu.
    var claim = "Back";
    var tries = 0;
    var maxTries = TRIES;
    var retryTimer = null;
    var openedAt = 0;
    // Dernier message reçu, et dernière vérification (performance.now()).
    var heardAt = 0;
    var beating = false;
    var checkedAt = 0;

    function readSeat(store) {
        try { return JSON.parse(window[store].getItem(SEAT_KEY)); } catch (e) { return null; }
    }

    function saveSeat(left) {
        savedAt = Date.now();
        var text = JSON.stringify({ code: seat.code, token: seat.token, at: savedAt, left: left });
        try { window.localStorage.setItem(SEAT_KEY, text); } catch (e) {}
        try {
            if (left) window.sessionStorage.removeItem(SEAT_KEY);
            else window.sessionStorage.setItem(SEAT_KEY, text);
        } catch (e) {}
    }

    // Oublie la place ; dans le navigateur aussi, sauf si un autre onglet y a
    // mis la sienne.
    function forgetSeat() {
        var kept = readSeat("localStorage");
        try {
            window.sessionStorage.removeItem(SEAT_KEY);
            if (kept && seat && kept.token === seat.token) window.localStorage.removeItem(SEAT_KEY);
        } catch (e) {}
        seat = null;
    }

    function playerName() {
        try { return window.localStorage.getItem("ballistic_name") || ""; } catch (e) { return ""; }
    }

    function push(text) {
        // Heure d'arrivée : l'onglet caché ne dessine plus, mais les messages
        // arrivent quand même ; le jeu sait ainsi depuis quand le serveur attend.
        inbox.push({ bytes: encoder.encode(text), at: performance.now() });
    }

    // Abandonne la socket sans attendre sa fermeture (elle peut traîner).
    function detach() {
        clearTimeout(retryTimer);
        retryTimer = null;
        if (!socket) return;
        var old = socket;
        socket = null;
        old.onopen = old.onmessage = old.onclose = old.onerror = null;
        old.close();
    }

    function open() {
        detach();
        openedAt = heardAt = performance.now();
        beating = false;
        var ws;
        try {
            ws = new WebSocket(url);
        } catch (e) {
            dropped();
            return;
        }
        socket = ws;
        ws.onopen = function () {
            heardAt = performance.now();
            if (state === 4) {
                ws.send(JSON.stringify({ type: "Join", code: seat.code, token: seat.token, claim: claim, name: playerName() }));
            } else {
                state = 2;
            }
        };
        ws.onmessage = function (e) {
            if (typeof e.data === "string") received(e.data);
        };
        ws.onclose = ws.onerror = dropped;
    }

    function received(text) {
        heardAt = performance.now();
        if (text === ALIVE) {
            beating = true;
            return;
        }
        var msg = {};
        try { msg = JSON.parse(text); } catch (e) {}
        push(text);
        if (msg.type === "Seat") {
            seat = { code: msg.code, token: msg.token };
            saveSeat(false);
            state = 2;
            tries = 0;
            maxTries = TRIES;
            claim = "Back";
        } else if (msg.type === "Replaced") {
            // Une autre page a pris la place : ne pas la lui reprendre.
            try { window.sessionStorage.removeItem(SEAT_KEY); } catch (e) {}
            seat = null;
            detach();
            state = 3;
        } else if (msg.type === "Error" && state === 4) {
            // Le salon n'existe plus, ou la place est perdue.
            forgetSeat();
            detach();
            state = 3;
        }
    }

    // Connexion perdue : on essaie de revenir si on avait une place.
    function dropped() {
        detach();
        if (!seat || tries >= maxTries) {
            state = 3;
            return;
        }
        state = 4;
        retryTimer = setTimeout(open, RETRY[Math.min(tries, RETRY.length - 1)]);
        tries += 1;
    }

    setInterval(function () {
        var now = performance.now();
        // La page n'a pas tourné (ordinateur en veille, onglet gelé) : les
        // messages arrivés entre-temps ne sont peut-être pas encore lus.
        var stalled = now - checkedAt > 3000;
        checkedAt = now;
        if (stalled) {
            heardAt = Math.max(heardAt, now - SILENCE + 3000);
            return;
        }
        if (seat && state === 2 && Date.now() - savedAt > 60000) saveSeat(false);
        if (!socket) return;
        if (beating && now - heardAt > SILENCE) dropped();
        else if (state === 4 && now - openedAt > TRY_TIME) dropped();
    }, 1000);

    // Le réseau revient : inutile d'attendre le prochain essai.
    window.addEventListener("online", function () {
        if (state === 4 && retryTimer) open();
    });
    window.addEventListener("pagehide", function () {
        if (seat && (state === 2 || state === 4)) saveSeat(false);
    });

    miniquad_add_plugin({
        name: "ballistic_net",
        version: 4,
        register_plugin: function (importObject) {
            importObject.env.net_server_url = function (ptr, cap) {
                var bytes = encoder.encode(serverUrl());
                if (bytes.length > cap) return 0;
                new Uint8Array(wasm_memory.buffer, ptr, bytes.length).set(bytes);
                return bytes.length;
            };
            importObject.env.net_connect = function (ptr, len) {
                url = read(ptr, len);
                inbox = [];
                seat = null;
                tries = 0;
                state = 1;
                open();
            };
            // Reprend la place retenue par une visite toute récente, s'il y
            // en a une (1), sinon ne fait rien (0).
            importObject.env.net_resume = function (ptr, len) {
                var mine = readSeat("sessionStorage");
                var saved = mine || readSeat("localStorage");
                if (!saved || !saved.token || saved.left || !(Date.now() - saved.at < SEAT_AGE)) return 0;
                url = read(ptr, len);
                inbox = [];
                seat = { code: saved.code, token: saved.token };
                claim = mine ? "Reload" : "Reopen";
                tries = 0;
                maxTries = 2;
                state = 4;
                open();
                return 1;
            };
            // Jeton de notre ancienne place dans le salon `code` (vide sinon).
            importObject.env.net_load_token = function (code, len, ptr, cap) {
                var saved = readSeat("localStorage");
                if (!saved || !saved.token || saved.code !== read(code, len)) return 0;
                var bytes = encoder.encode(saved.token);
                if (bytes.length > cap) return 0;
                new Uint8Array(wasm_memory.buffer, ptr, bytes.length).set(bytes);
                return bytes.length;
            };
            importObject.env.net_send = function (ptr, len) {
                if (socket && state === 2) socket.send(read(ptr, len));
            };
            importObject.env.net_state = function () { return state; };
            importObject.env.net_next_len = function () {
                return inbox.length ? inbox[0].bytes.length : -1;
            };
            // Secondes depuis l'arrivée du prochain message (0 sans message).
            importObject.env.net_next_age = function () {
                return inbox.length ? (performance.now() - inbox[0].at) / 1000 : 0;
            };
            importObject.env.net_take = function (ptr) {
                var msg = inbox.shift().bytes;
                new Uint8Array(wasm_memory.buffer, ptr, msg.length).set(msg);
            };
            // Pseudo mémorisé dans le navigateur (localStorage), pour la prochaine fois.
            importObject.env.net_load_name = function (ptr, cap) {
                var name = "";
                try { name = window.localStorage.getItem("ballistic_name") || ""; } catch (e) {}
                var bytes = encoder.encode(name);
                if (bytes.length > cap) return 0;
                new Uint8Array(wasm_memory.buffer, ptr, bytes.length).set(bytes);
                return bytes.length;
            };
            importObject.env.net_save_name = function (ptr, len) {
                try { window.localStorage.setItem("ballistic_name", read(ptr, len)); } catch (e) {}
            };
            // Langue (0 : français, 1 : anglais), mémorisée dans le navigateur ;
            // la première fois, celle du navigateur.
            importObject.env.net_load_lang = function () {
                var lang = null;
                try { lang = window.localStorage.getItem("ballistic_lang"); } catch (e) {}
                if (lang === "fr") return 0;
                if (lang === "en") return 1;
                var nav = (navigator.language || "fr").toLowerCase();
                return nav.indexOf("fr") === 0 ? 0 : 1;
            };
            importObject.env.net_save_lang = function (english) {
                try { window.localStorage.setItem("ballistic_lang", english ? "en" : "fr"); } catch (e) {}
            };
            importObject.env.net_close = function () {
                // Départ voulu : la place est rendue tout de suite. Coupé, on
                // ne peut pas le dire : on garde le jeton, au cas où le joueur
                // retape le code, mais la page n'y retournera pas d'elle-même.
                if (seat && state === 2) {
                    socket.send('{"type":"Leave"}');
                    forgetSeat();
                } else if (seat) {
                    saveSeat(true);
                }
                seat = null;
                detach();
                inbox = [];
                state = 0;
            };
        },
    });
})();
