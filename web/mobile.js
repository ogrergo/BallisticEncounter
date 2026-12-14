// Téléphones et tablettes : taille d'affichage, clavier virtuel, plein écran.
// Chargé après gl.js et avant load(). Appelé depuis crates/client/src/mobile.rs.
(function () {
    // Le jeu est dessiné pour un écran d'au moins MIN_W x MIN_H points.
    // Sur un écran plus petit (téléphone), tout est réduit d'autant : même
    // mise en page qu'au PC, en plus petit.
    var MIN_W = 1280;
    var MIN_H = 720;

    function zoom(w, h) {
        if (!w || !h) return 1;
        return Math.max(1, MIN_W / w, MIN_H / h);
    }

    // miniquad lit l'échelle (dpi_scale) une seule fois au démarrage et
    // divise toutes les tailles en pixels par elle. On lui donne donc une
    // échelle fixe (BASE), puis on fait varier la taille réelle du canevas
    // (et la position du doigt) : points du jeu = points CSS x zoom.
    // BASE : pixels du canevas par point du jeu, choisie pour que le
    // canevas ait à peu près la définition de l'écran (2x au plus, pour ne
    // pas trop charger les téléphones), au zoom attendu sur cet appareil.
    // Toujours un entier : avec une échelle fractionnaire, macroquad perd
    // des textures de lettres (« glBindTexture ... deleted texture »).
    var ratio = Math.min(window.devicePixelRatio || 1, 2);
    var shortSide = Math.min(screen.width, screen.height) || MIN_H;
    var longSide = Math.max(screen.width, screen.height) || MIN_W;
    var BASE = Math.max(1, Math.round(ratio / zoom(longSide, shortSide)));

    function scale() {
        var canvas = document.getElementById("glcanvas");
        var w = canvas ? canvas.clientWidth : window.innerWidth;
        var h = canvas ? canvas.clientHeight : window.innerHeight;
        return BASE * zoom(w, h);
    }

    // Remplace l'échelle de gl.js : celle que lit miniquad au démarrage, et
    // celle des tailles de canevas et des positions de souris ou de doigt.
    importObject.env.dpi_scale = function () { return BASE; };
    window.dpi_scale = scale;

    // --- Clavier virtuel -------------------------------------------------
    // Un canevas ne fait pas sortir le clavier d'un téléphone. Quand le jeu
    // attend du texte (pseudo, code du salon), un vrai champ invisible est
    // posé exactement sur le champ dessiné : le doigt le touche directement,
    // ce que tous les navigateurs acceptent pour ouvrir le clavier (Safari
    // refuse souvent une ouverture lancée par le script). Les lettres tapées
    // sont renvoyées au jeu comme des touches.
    var SENTINEL = " ";
    var input = document.createElement("input");
    input.type = "text";
    input.id = "mobile-input";
    input.autocomplete = "off";
    input.autocapitalize = "off";
    input.spellcheck = false;
    input.setAttribute("autocorrect", "off");
    input.setAttribute("enterkeyhint", "done");
    input.value = SENTINEL;
    // Zone du champ en points du jeu, ou null s'il n'y en a pas.
    var field = null;

    // Pose le champ invisible sur la zone (points du jeu -> points CSS).
    function place() {
        if (!field) {
            input.style.display = "none";
            return;
        }
        var k = BASE / scale();
        input.style.display = "block";
        input.style.left = field.x * k + "px";
        input.style.top = field.y * k + "px";
        input.style.width = field.w * k + "px";
        input.style.height = field.h * k + "px";
    }

    function sendKey(code) {
        if (!wasm_exports) return;
        wasm_exports.key_down(code, 0, false);
        wasm_exports.key_up(code, 0);
    }

    input.addEventListener("input", function () {
        var v = input.value;
        if (v.indexOf(SENTINEL) === -1) {
            // Le caractère témoin a été effacé : retour arrière.
            sendKey(259);
            v = v.replace(SENTINEL, "");
        } else {
            v = v.replace(SENTINEL, "");
        }
        for (var ch of v) {
            if (wasm_exports) wasm_exports.key_press(ch.codePointAt(0));
        }
        input.value = SENTINEL;
    });
    input.addEventListener("keydown", function (e) {
        if (e.key === "Enter") {
            e.preventDefault();
            sendKey(257);
            input.blur();
        } else if (e.key === "Backspace" && input.value === SENTINEL) {
            // Champ vide côté navigateur : l'événement input ne viendrait pas.
            e.preventDefault();
            sendKey(259);
        }
    });

    // --- Plein écran -----------------------------------------------------
    var touched = false;
    function fullscreen() {
        var el = document.documentElement;
        var request = el.requestFullscreen || el.webkitRequestFullscreen;
        if (!request || document.fullscreenElement || document.webkitFullscreenElement) return;
        try {
            var p = request.call(el, { navigationUI: "hide" });
            if (p && p.then) {
                p.then(function () {
                    if (screen.orientation && screen.orientation.lock) {
                        screen.orientation.lock("landscape").catch(function () {});
                    }
                }).catch(function () {});
            }
        } catch (e) {}
    }

    window.addEventListener("load", function () {
        document.body.appendChild(input);
        var canvas = document.getElementById("glcanvas");
        // Fin d'un toucher : un geste de l'utilisateur, seul moment où le
        // navigateur accepte d'ouvrir le clavier ou de passer en plein écran.
        canvas.addEventListener("touchend", function () {
            touched = true;
            if (field) {
                // Le champ vient d'apparaître sous le doigt (« Rejoindre un
                // salon ») : on essaie d'ouvrir le clavier tout de suite.
                input.focus({ preventScroll: true });
            } else {
                input.blur();
                fullscreen();
            }
        });
        // Bloque le zoom à deux doigts de Safari.
        document.addEventListener("gesturestart", function (e) { e.preventDefault(); });
        // Le champ suit l'écran (le clavier fait remonter le jeu), et le
        // clavier se range quand le jeu n'attend plus de texte.
        (function check() {
            place();
            if (!field && document.activeElement === input) input.blur();
            requestAnimationFrame(check);
        })();
    });

    miniquad_add_plugin({
        name: "ballistic_mobile",
        version: 1,
        register_plugin: function (importObject) {
            importObject.env.mobile_text_field = function (x, y, w, h) {
                field = w > 0 ? { x: x, y: y, w: w, h: h } : null;
                place();
            };
            // Part de la hauteur de l'écran encore visible (le clavier
            // virtuel cache le bas).
            importObject.env.mobile_visible = function () {
                var vv = window.visualViewport;
                if (!vv || !window.innerHeight || document.activeElement !== input) return 1;
                return Math.max(0.2, Math.min(1, vv.height / window.innerHeight));
            };
        },
    });
})();
