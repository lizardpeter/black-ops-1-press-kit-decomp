function Play() {
    clearInterval(nInterval);
    play();
}
stop();
var nInterval = setInterval(Play, 2000);
