// SPDX-License-Identifier: GPL-3.0-or-later
#include "flight.hpp"
#define CHECK(expr) if(!(expr)) return __LINE__
int main() {
    yao::Flight f;
    auto v=f.Motion(.033f,{},0,5,5);
    CHECK(!v.x && !v.y && !v.z);
    for (int i=0;i<30;++i) v=f.Motion(1.f/30,{1,0,0},0,5,5);
    float first=v.y;
    CHECK(first>10 && first<20 && v.z==0);
    for (int i=0;i<90;++i) v=f.Motion(1.f/30,{1,0,0},0,5,5);
    CHECK(v.y==40 && !v.x);
    for (int i=0;i<75;++i) v=f.Motion(1.f/30,{1,0,0},trainer::kDegToRad*90,5,5);
    CHECK(v.x<-39 && std::abs(v.y)<.1f);
    for (int i=0;i<35;++i) v=f.Motion(1.f/30,{},0,5,5);
    CHECK(!f.speed && !v.z);
    CHECK(f.Motion(.05f,{0,0,1},0,5,5).z>0);
    CHECK(f.Motion(.1f,{0,0,-1},0,5,5).z<0);
    CHECK(f.Motion(.1f,{0,0,-1},0,.3f,.3f).z==0);
    f.Motion(2.f,{1,1,0},0,5,5);
    CHECK(f.speed<=1.21f);
    for (int hz : {20,30,60,120}) {
        yao::Flight analog;
        analog.yaw=3.13f;
        const float dt=1.f/hz;
        for (int i=0;i<3*hz;++i) {
            v=analog.Motion(dt,{.5f,0,0},-3.13f,5,5);
            CHECK(v.y<0 && std::abs(v.x)<.3f);
        }
        CHECK(std::abs(analog.speed-20.f)<.01f);
        for (int i=0;i<hz;++i) v=analog.Motion(dt,{},0,5,5);
        CHECK(!v.x && !v.y && !v.z);
    }
}
