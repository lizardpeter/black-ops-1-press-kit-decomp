stop();
Mouse.hide();
var listener = new Object();
listener.complete = function() {
    play();
};
introseq.addEventListener("complete", listener);
introseq._width = Stage.width;
introseq._height = Stage.width * 0.5625;
introseq._x = -(_root.w - 1280) / 2 + (_root.w - introseq._width) / 2;
introseq._y = -(_root.h - 720) / 2 + (_root.h - introseq._height) / 2;
video11._width = Stage.width;
video11._height = Stage.width * 0.5625;
video11._x = -(_root.w - 1280) / 2;
video11._y = -(_root.h - 720) / 2 + (_root.h - video11._height) / 2;
introseq.contentPath = "payload/intro/IntroSeq.mp4";
introseq.play();
