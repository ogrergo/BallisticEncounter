// Plugin réseau du jeu : une WebSocket, messages texte (JSON).
// Enregistré auprès du chargeur miniquad (gl.js), appelé depuis crates/client/src/net.rs.
(function () {
    var socket = null;
    var inbox = [];
    // 0 : fermé, 1 : connexion en cours, 2 : ouvert, 3 : perdu.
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

    miniquad_add_plugin({
        name: "ballistic_net",
        version: 3,
        register_plugin: function (importObject) {
            importObject.env.net_server_url = function (ptr, cap) {
                var bytes = encoder.encode(serverUrl());
                if (bytes.length > cap) return 0;
                new Uint8Array(wasm_memory.buffer, ptr, bytes.length).set(bytes);
                return bytes.length;
            };
            importObject.env.net_connect = function (ptr, len) {
                var url = read(ptr, len);
                if (socket) { socket.onclose = null; socket.close(); }
                inbox = [];
                state = 1;
                var ws;
                try {
                    ws = new WebSocket(url);
                } catch (e) {
                    state = 3;
                    return;
                }
                socket = ws;
                ws.onopen = function () { if (socket === ws) state = 2; };
                ws.onmessage = function (e) {
                    // Heure d'arrivée : l'onglet caché ne dessine plus, mais
                    // les messages arrivent quand même ; le jeu sait ainsi
                    // depuis quand le serveur attend.
                    if (socket === ws && typeof e.data === "string") inbox.push({ bytes: encoder.encode(e.data), at: performance.now() });
                };
                ws.onclose = function () { if (socket === ws) state = 3; };
                ws.onerror = function () { if (socket === ws) state = 3; };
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
                if (socket) { socket.onclose = null; socket.close(); socket = null; }
                inbox = [];
                state = 0;
            };
        },
    });
})();
