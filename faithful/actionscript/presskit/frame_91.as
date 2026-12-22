function stopRoll2() {
    prevFrame();
}
stop();
music.start(0, 999999);
videos.trl_1.onRelease = function() {
    play();
    vid = 1;
    music.stop();
};
videos.trl_2.onRelease = function() {
    play();
    vid = 2;
    music.stop();
};
videos.trl_3.onRelease = function() {
    play();
    vid = 3;
    music.stop();
};
videos.trl_4.onRelease = function() {
    play();
    vid = 4;
    music.stop();
};
videos.trl_5.onRelease = function() {
    play();
    vid = 5;
    music.stop();
};
videos.trl_6.onRelease = function() {
    play();
    vid = 6;
    music.stop();
};
