fscommand("showmenu", "false");
Stage.scaleMode = "noScale";
Stage.align = "TL";
onEnterFrame = function() {
    _root.w = Stage.width;
    _root.h = Stage.height;
    shell._x = _root.w / 2 - 640;
    shell._y = _root.h / 2 - 360;
};
yes.onRelease = function() {
    shell.loadMovie("COD7-DVD.swf");
    fscommand("fullscreen", "true");
    no._visible = false;
    yes._visible = false;
    txt._visible = false;
    launch._visible = false;
};
no.onRelease = function() {
    fscommand("quit");
};
