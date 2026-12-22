stop();
Mouse.show();
nav.wallpaper.onRelease = function() {
    gotoAndPlay("Wallpaper");
};
nav.videos.onRelease = function() {
    gotoAndPlay("Videos");
};
nav.screens.onRelease = function() {
    gotoAndPlay("Screens");
};
nav.URL.onRelease = function() {
    getURL("http://www.callofduty.com", "_blank");
};
Xclose.onRelease = function() {
    fscommand("quit");
};
