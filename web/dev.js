// Mode développeur : montre dans les salons les mécaniques encore en essai.
// Activer : ouvrir la page avec ?dev (mémorisé dans ce navigateur).
// Désactiver : ouvrir la page avec ?dev=0.
// Appelé depuis crates/client/src/dev.rs.
(function () {
    var KEY = "ballistic_dev";

    function devMode() {
        var param = new URLSearchParams(window.location.search).get("dev");
        try {
            if (param === "0" || param === "false") localStorage.removeItem(KEY);
            else if (param !== null) localStorage.setItem(KEY, "1");
            return localStorage.getItem(KEY) === "1";
        } catch (e) {
            // Stockage refusé : on s'en tient au paramètre d'URL.
            return param !== null && param !== "0" && param !== "false";
        }
    }

    miniquad_add_plugin({
        name: "ballistic_dev",
        version: 1,
        register_plugin: function (importObject) {
            importObject.env.dev_mode = function () { return devMode() ? 1 : 0; };
        },
    });
})();
