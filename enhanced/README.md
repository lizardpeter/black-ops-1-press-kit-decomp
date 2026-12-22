# Enhanced C++
Independent optional enhancement layer on faithful C++ library. Contains a gallery loading/index consistency fix with a regression test, working menu music (B0002) and click-to-seek. The primary new development target is enhanced-rust. No changes to faithful application semantics.

Build with the root CMake project and -DPRESSKIT_BUILD_PLAYER=ON. Separate executable: build/enhanced/presskit_player_enhanced. The shared host selects the enhanced behaviour at compile time, not in the faithful target. Qt remains a reference C++ host dependency.
