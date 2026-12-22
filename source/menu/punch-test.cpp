// SPDX-License-Identifier: GPL-3.0-or-later
#include "punch.hpp"
using namespace shvi;
using sdk::EngineHash;
namespace {
using Word=std::uint64_t;
Word op,args[32],out[4];
int indexArg=0, launches=0, panels=0, wounds=0, blood=0, hp=200;
bool attack=false,hit=false,vehicle=false,armed=false,player=false;
bool parked=false,clear=true,reverse=false,side=false,touching=false,walking=false;
float separation=1.51f;
Word* call() {
    std::fill_n(out,4,0);
    if (op==EngineHash("DOES_ENTITY_EXIST") || op==EngineHash("IS_SCREEN_FADED_IN")) out[0]=1;
    if (op==EngineHash("IS_CONTROL_PRESSED")) out[0]=attack;
    if (op==EngineHash("GET_CURRENT_PED_WEAPON")) *reinterpret_cast<unsigned*>(args[2])=armed?1:parked?0x5595784f:0xa2719263;
    if (op==EngineHash("GET_MELEE_TARGET_FOR_PED")) out[0]=vehicle?0:2;
    if (op==EngineHash("GET_CLOSEST_VEHICLE")) out[0]=vehicle && !parked?3:0;
    if (op==EngineHash("GET_ENTITY_FORWARD_VECTOR")) {
        if (args[0]==3 && side) out[0]=to_slot(1.f)<<32;
        else out[0]=to_slot(args[0]==3 && reverse?-1.f:1.f);
    }
    if (op==EngineHash("GET_ENTITY_SPEED")) out[0]=to_slot(walking?1.f:0.f);
    if (op==EngineHash("IS_ENTITY_TOUCHING_ENTITY")) out[0]=touching;
    if (op==EngineHash("GET_ENTITY_COORDS") && args[0]==3) out[0]=to_slot(separation);
    if (op==EngineHash("HAS_ENTITY_CLEAR_LOS_TO_ENTITY")) out[0]=clear;
    if (op==EngineHash("IS_ENTITY_A_VEHICLE")) out[0]=args[0]==3;
    if (op==EngineHash("IS_ENTITY_A_PED")) out[0]=args[0]==2;
    if (op==EngineHash("IS_PED_A_PLAYER")) out[0]=player;
    if (op==EngineHash("HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY")) out[0]=hit;
    if (op==EngineHash("GET_ENTITY_HEALTH")) out[0]=hp;
    if (op==EngineHash("SET_ENTITY_HEALTH")) hp=int(args[2]);
    if (op==EngineHash("SET_ENTITY_VELOCITY")) ++launches;
    if (op==EngineHash("SET_VEHICLE_DOOR_BROKEN")) ++panels;
    if (op==EngineHash("APPLY_PED_BLOOD_DAMAGE_BY_ZONE")) ++wounds;
    if (op==EngineHash("_ADD_BLOOD_POOLS_FOR_PED")) ++blood;
    return out;
}
}
#define CHECK(expr) if(!(expr)) return __LINE__
int main() {
    shvi_api apiTable{};
    apiTable.size=sizeof(apiTable);
    apiTable.native_exists=[](Word){return 1;};
    apiTable.native_init=[](Word h){op=h;indexArg=0;};
    apiTable.native_push64=[](Word arg){args[indexArg++]=arg;};
    apiTable.world_get_all=[](std::uint32_t,shvi_entity_ref* refs,int){
        if (!parked) return 0;
        refs[0].lo=3;
        return 1;
    };
    apiTable.native_call=call;
    api()=&apiTable;
    yao::Punch ability;
    trainer::Ctx c{};
    c.ped.lo=1;
    auto tick=[&](int delta=33){c.nowMs+=delta;ability.Tick(c,false);};
    ui::Menu menu("Test");
    ability.Build(menu);
    menu.SetOpen(true);
    menu.Handle(ui::Action::Select);
    auto swing=[&]{
        attack=true;hit=false;tick();
        hit=true;tick();tick();
        attack=false;tick(1100);
    };
    swing();CHECK(!launches);
    menu.Handle(ui::Action::Select);
    armed=true;swing();CHECK(!launches);
    armed=false;player=true;swing();CHECK(!launches);
    player=false;attack=true;hit=true;tick();tick();
    CHECK(!launches);
    attack=false;tick(1100);
    swing();CHECK(launches==1 && wounds==1 && hp==110 && blood==1);
    tick(800);tick(800);tick(800);tick(800);CHECK(hp==80);
    vehicle=true;swing();CHECK(launches==2 && panels==6 && hp==80);
    menu.Handle(ui::Action::Select);
    swing();CHECK(launches==2);
    menu.Handle(ui::Action::Select);
    parked=true;
    auto testCar=[&]{
        attack=true;hit=false;tick();tick(200);tick(80);
        attack=false;tick(1100);
    };
    clear=false;testCar();CHECK(launches==2);
    clear=true;separation=-1.51f;testCar();CHECK(launches==2);
    separation=4.f;testCar();CHECK(launches==2);
    side=true;separation=3.f;testCar();CHECK(launches==2);
    separation=1.51f;testCar();CHECK(launches==3 && panels==12);
    side=false;separation=3.f;testCar();CHECK(launches==4);
    reverse=true;testCar();CHECK(launches==5);
    walking=touching=true;tick();tick(350);CHECK(launches==6);
    armed=true;vehicle=parked=false;tick(250);tick(400);CHECK(launches==7);armed=false;
    touching=walking=false;tick(400);
    attack=true;hit=false;tick();hit=true;tick(50);CHECK(launches==8);
    tick(500);hit=false;tick();hit=true;tick();CHECK(launches==9);

    // Contact observed during a stationary attack should not consume the next shove.
    menu.Handle(ui::Action::Select);
    menu.Handle(ui::Action::Select);
    attack=true;hit=false;vehicle=parked=touching=true;separation=3.f;tick(500);
    CHECK(launches==9);
    attack=false;walking=true;tick();CHECK(launches==10);
    tick(350);CHECK(launches==10);
    touching=false;separation=5.f;tick();
    touching=true;separation=3.f;tick();CHECK(launches==11);
}

