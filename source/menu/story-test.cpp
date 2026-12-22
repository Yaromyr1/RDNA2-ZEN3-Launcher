// SPDX-License-Identifier: GPL-3.0-or-later
#include "trainer.hpp"
#include <windows.h>
#include "story.hpp"
#include "travel.hpp"
using namespace shvi;
using sdk::EngineHash;
using ui::Action;
namespace {
std::uint64_t hashId,args[32],result[4];
int count=0, balance=422, writes=0, starter=0, condition=0;
unsigned character=0x072B3FF4;
float score=4;
bool busy=false, refused=false, empty=false;
std::uint64_t* call(){
    result[0]=0;
    if(hashId==EngineHash("IS_SCREEN_FADED_IN")) result[0]=1;
    if(hashId==EngineHash("VI_GET_PLAYER_CHARACTER_HASH")) result[0]=character;
    if(hashId==EngineHash("VI_CASH")) result[0]=balance;
    if(hashId==EngineHash("YAO_SET_WALLET")){
        ++writes;
        if(busy) result[0]=-3;
        else if(refused) result[0]=-2;
        else if(empty) result[0]=-8;
        else result[0]=balance=int(args[0]);
    }
    if(hashId==EngineHash("VI_GIVE_ITEM")) {++starter;result[0]=1;}
    if(hashId==EngineHash("_0xDBC5FD94E329B1B7"))result[0]=to_slot(score);
    if(hashId==EngineHash("_0x4FA3A918D3A62600"))score=from_slots<float>(args+1);
    if(hashId==EngineHash("_0x8E7E5529D775CC9F"))result[0]=condition;
    if(hashId==EngineHash("_0xB99BA0E3611EFFBB"))condition=int(args[1]);
    if(hashId==EngineHash("_0x6FD083FFCF8D1155"))result[0]=score==4?7:5;
    return result;
}
}
#define CHECK(expr) if (!(expr)) {std::printf("Failed line %d: %s\n",__LINE__,#expr);return 1;}
int main(){
    shvi_api host{};
    host.size=sizeof(host);
    host.native_exists=[](std::uint64_t){return 1;};
    host.native_init=[](std::uint64_t id){hashId=id;count=0;};
    host.native_push64=[](std::uint64_t v){args[count++]=v;};
    host.native_call=call;
    api()=&host;
    ui::Menu m("Test");
    yao::Story s;
    s.Build(m);
    m.SetOpen(true);
    s.Tick(true);
    m.Handle(Action::Select);
    m.Handle(Action::Right);
    CHECK(score==-26);
    m.Handle(Action::Down);m.Handle(Action::Down);m.Handle(Action::Select);
    CHECK(score==4);
    m.Handle(Action::Back);m.Handle(Action::Down);m.Handle(Action::Select);
    CHECK(s.Number(m,'1') && s.Number(m,0x62) && s.Number(m,'3'));
    CHECK(balance==422 && s.Handle(m,Action::Select) && balance==123);
    CHECK(s.people[0].previousCash==422);
    for(char c:std::string("999999")) CHECK(s.Number(m,c));
    CHECK(s.Handle(m,Action::Select) && balance==20000);
    s.Request(20001);s.Request(-1);
    CHECK(writes==2 && balance==20000);
    CHECK(s.Handle(m,Action::Left) && balance==19999);
    s.Request(0);
    CHECK(balance==0);
    refused=true;s.Request(50);
    CHECK(balance==0 && s.people[0].previousCash==19999);
    refused=false;busy=true;s.Request(20);s.Request(55);
    CHECK(s.pending==55 && balance==0);
    busy=false;s.StepCash(GetTickCount64());
    CHECK(balance==55 && s.pending==-1 && s.people[0].previousCash==0);
    busy=true;s.Request(99);character=0xD058819F;
    s.StepCash(GetTickCount64());CHECK(balance==55 && s.pending==-1);
    character=0x072B3FF4;busy=false;empty=true;balance=0;
    s.Request(100);s.Request(120);s.StepCash(GetTickCount64());
    CHECK(starter==1);
    balance=1;empty=false;s.StepCash(GetTickCount64());
    CHECK(balance==120 && s.people[0].previousCash==0);
    busy=true;s.Request(15);s.StepCash(s.started+4501);
    CHECK(balance==120 && s.pending==-1);
}

