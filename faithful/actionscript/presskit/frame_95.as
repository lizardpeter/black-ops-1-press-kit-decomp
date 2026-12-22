function checkCounter() {
    counter++;
    if (counter == 50) {
        resetCounter();
        clearInterval(myInterval);
        Mouse.hide();
        Vmouse = 0;
    }
}
function resetCounter() {
    counter = 0;
}
stop();
nav._visible = false;
Xclose._visible = false;
Mouse.hide();
Vmouse = 0;
Mouse.addListener(this);
onMouseMove = function() {
    Mouse.show();
    Vmouse = 1;
    counter = 0;
};
onMouseDown = function() {
    Mouse.show();
    Vmouse = 1;
    counter = 0;
};
control.onEnterFrame = function() {
    if (Vmouse == 1) {
        checkCounter();
        _root.ypos = _root.h - (_root.h - 720) / 2 - 100;
    } else {
        _root.ypos = _root.h - (_root.h - 720) / 2 + 50;
    }
};
_root.ypos = _root.h - (_root.h - 720) / 2 - 100;
movctrl.close.onRelease = function() {
    control.onEnterFrame = stopRoll2;
};
var vlistener = new Object();
vlistener.complete = function() {
    control.onEnterFrame = stopRoll2;
};
video1.addEventListener("complete", vlistener);
if (vid == 1) {
    video1.contentPath = "payload/movies/1.BlackOpsMPTeaser.mp4";
    video1.play();
}
if (vid == 2) {
    video1.contentPath = "payload/movies/2.PrestigeEditionVideo.mp4";
    video1.play();
}
if (vid == 4) {
    video1.contentPath = "payload/movies/4.UncutRevealTrailer.mp4";
    video1.play();
}
if (vid == 5) {
    video1.contentPath = "payload/movies/5.DebutTeaseTrailer.mp4";
    video1.play();
}
if (vid == 6) {
    video1.contentPath = "payload/movies/6.Wagermatch.mp4";
    video1.play();
}
video1._width = Stage.width;
video1._height = Stage.width * 0.5625;
video1._x = -(_root.w - 1280) / 2 + (_root.w - video1._width) / 2;
video1._y = -(_root.h - 720) / 2 + (_root.h - video1._height) / 2;
movctrl.onEnterFrame = function() {
    this._y -= Math.ceil((this._y - _root.ypos) / 5);
    timecode = Math.round(video1.totalTime);
    tmins = Math.floor(timecode / 60);
    tsecs = Math.floor(timecode % 60);
    tmins = tmins < 10 ? "0" + tmins : tmins;
    tsecs = tsecs < 10 ? "0" + tsecs : tsecs;
    vidTime = tmins + ":" + tsecs;
    htimecode = Math.round(video1.playheadTime);
    hmins = Math.floor(htimecode / 60);
    hsecs = Math.floor(htimecode % 60);
    hmins = hmins < 10 ? "0" + hmins : hmins;
    hsecs = hsecs < 10 ? "0" + hsecs : hsecs;
    headTime = hmins + ":" + hsecs;
    movctrl.displayTime = headTime + "/" + vidTime;
};
video1.playPauseButton = movctrl.PlayPause_btn;
video1.seekBar = movctrl.SeekBar;
