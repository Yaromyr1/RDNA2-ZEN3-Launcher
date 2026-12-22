// SPDX-License-Identifier: GPL-3.0-or-later
// Exercise the menu callbacks with a fake Story Mode host. No game or save required.
#include "trainer-actions.hpp"
#include <cstdlib>
#include <bit>
#include <fstream>
#include <unordered_set>
#include <iostream>
namespace {
using u32 = std::uint32_t;
using u64 = std::uint64_t;
using shvi::sdk::EngineHash;
#define CHECK(test) do { if (!(test)) { std::cerr << "failed line " << __LINE__ << ": " #test "\n"; std::exit(1); } } while (0)
u64 hash, ped = 7, car = 0, service = 1;
u32 clockMs = 100, give = 1, draw = 0, held = 0, character = 0x072B3FF4, serial = 0, equipped = 0, tracked = 0;
int grants = 0, draws = 0, refills = 0, swaps = 0, finishes = 0;
std::vector<u64> args;
float expectedTraffic=.9f;
int repairs=0, washes=0, flips=0, heals=0, clears=0, hours=0, traffic=0, peds=0;
bool nearby=true, exists=true;
bool entering=false,stolen=true;
int ownershipWrites=0,saveRequests=0;
std::string logline;
u64* Native() {
    alignas(16) static u64 result[4];
    std::fill_n(result, 4, 0);
    if (hash == EngineHash("SET_VEHICLE_FIXED")) {CHECK(car && args[0]==car); ++repairs;}
    if (hash == EngineHash("SET_VEHICLE_DIRT_LEVEL")) ++washes;
    if (hash == EngineHash("SET_VEHICLE_ON_GROUND_PROPERLY")) ++flips;
    if (hash == EngineHash("SET_ENTITY_HEALTH")) ++heals;
    if (hash == EngineHash("CLEAR_PLAYER_WANTED_LEVEL")) ++clears;
    if (hash == EngineHash("ADD_TO_CLOCK_TIME")) {CHECK(args[0]==1); ++hours;}
    if (hash == EngineHash("SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME") ||
        hash == EngineHash("SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME") ||
        hash == EngineHash("SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME")) {
        CHECK(std::bit_cast<float>(u32(args[0]))==expectedTraffic);
        ++traffic;
    }
    if (hash == EngineHash("SET_PED_DENSITY_MULTIPLIER_THIS_FRAME")) ++peds;
    if (hash == EngineHash("IS_PED_GETTING_INTO_A_VEHICLE")) result[0]=entering;
    if (hash == EngineHash("GET_ENTITY_COORDS") && args[0]!=ped && !nearby) result[0]=std::bit_cast<u32>(20.f);
    if (hash == EngineHash("PLAYER_PED_ID")) result[0] = ped;
    if (hash == EngineHash("GET_VEHICLE_PED_IS_USING")) result[0] = car;
    if (hash == EngineHash("VI_GET_PLAYER_CHARACTER_HASH")) result[0] = character;
    if (hash == EngineHash("VI_GET_STORY_VEHICLE_SERVICE")) result[0] = service;
    if (hash == EngineHash("DOES_ENTITY_EXIST")) result[0] = exists;
    if (hash == EngineHash("IS_PED_ON_FOOT")) result[0] = !car;
    if (hash == EngineHash("GET_ENTITY_MODEL")) result[0] = 123;
    if (hash == EngineHash("IS_SCREEN_FADED_IN")) result[0]=1;
    if (hash == EngineHash("_QUEUE_SAVEGAME_OPERATION")) {++saveRequests;result[0]=1;}
    if (hash == EngineHash("IS_VEHICLE_STOLEN")) result[0]=stolen;
    if (hash == EngineHash("SET_VEHICLE_IS_STOLEN")) {
        CHECK(args.size()==3 && args[0]==43 && args[2]==0 && equipped==tracked && serial==equipped);
        ++ownershipWrites;
        stolen=false;
    }
    if (hash == EngineHash("DECOR_GET_INT")) result[0] = serial;
    if (hash == EngineHash("VI_GET_STORY_VEHICLE_ITEM_SERIAL")) result[0] = equipped;
    if (hash == EngineHash("VI_GIVE_WEAPON")) {
        CHECK(args[0] == 0x5875B5DC);
        ++grants;
        result[0] = give;
    }
    if (hash == EngineHash("VI_DRAW_WEAPON")) { ++draws; result[0] = draw; }
    if (hash == EngineHash("GET_CURRENT_PED_WEAPON")) *reinterpret_cast<u32*>(args.at(2)) = held;
    if (hash == EngineHash("_REFILL_AMMO_IN_CURRENT_PED_WEAPON")) ++refills;
    return result;
}
int Script(u32, u32 offset, const u64* a, u32 n, u64* out, u32) {
    switch (offset) {
    case 0x4C5B7: *reinterpret_cast<u64*>(a[2]) = 101; *out = 1; break;
    case 0x6E0BD: out[0] = 55; out[1] = 66; break;
    case 0x6F19F: *reinterpret_cast<u64*>(a[3]) = 102; *out = 1; break;
    case 0x2756B9: *out = 103; break;
    case 0x2373F9: *out = tracked; break;
    case 0x3B079C: CHECK(n == 14 && !car && a[1] == 43); ++swaps; break;
    case 0x3A1A82: CHECK(!car && n == 9 && a[4] == equipped && a[5] == 55 && a[6] == 66); ++finishes; break;
    default: CHECK(false);
    }
    return SHVI_OK;
}
}
int main(int argc, char** argv) {
    shvi_api host{};
    host.size = sizeof(host);
    host.native_exists = [](u64){ return 1; };
    host.native_init = [](u64 h){ hash = h; args.clear(); };
    host.native_push64 = [](u64 v){ args.push_back(v); };
    host.native_call = Native;
    host.script_function_call = Script;
    host.log = [](const char* line){ logline = line; };
    shvi::api() = &host;
    yao::Trainer t;
    t.settings.showStatus = false;
    t.SetClock([]{return clockMs;});
    t.Refresh();
    t.Tick();
    shvi::ui::Menu menu("Test");
    t.BuildMenu(menu);
    auto select = [&](const char* title, const char* label) {
        for (const auto& tab : menu.Root().Items()) if (tab.label == title)
            for (const auto& row : tab.page->Items()) if (row.label == label) return row.onSelect();
        CHECK(false);
    };
    auto request = [&]{ select("Weapons", "Give and equip"); };
    auto swap = [&]{ select("Vehicle", "Make this my personal vehicle"); };
    auto check = [&]{ select("Vehicle", "Check personal vehicle"); };
    request();
    CHECK(grants == 1 && draws == 0);
    request();
    t.Tick();
    CHECK(grants == 1 && draws == 1);
    draw = 1;
    t.Tick();
    held = 0x5875B5DC;
    t.Tick();
    CHECK(logline.ends_with("equipped") && refills == 1);
    give = 2;
    request();
    t.Tick();
    CHECK(grants == 2 && refills == 2);
    give = 3;
    request();
    ped++;
    t.Tick();
    CHECK(grants == 3 && logline.ends_with("character changed"));
    request();
    clockMs += 3100;
    t.Tick();
    CHECK(logline.ends_with("timed out"));
    swap();
    CHECK(swaps == 0 && logline.ends_with("Enter a vehicle first"));
    car = 42;
    t.Tick();
    swap();
    car=0;
    clockMs+=60000;
    t.Tick();
    swap();
    CHECK(!swaps && logline.find("expired")!=std::string::npos);
    car=43;
    service=100;
    equipped=tracked=9;
    t.Tick();
    check();
    CHECK(!swaps && !finishes && logline.find("another car")!=std::string::npos);
    swap();
    swap();
    CHECK(!swaps && !finishes);
    car=0;
    t.Tick();
    swap();
    CHECK(swaps==1 && !finishes);
    serial=equipped=10;
    clockMs+=1100;
    t.Tick();
    CHECK(swaps==1 && finishes==1);
    exists=false; // Store removes the world entity before the read-back.
    tracked=10;
    clockMs+=250;
    t.Tick();
    exists=true;
    CHECK(logline.find("garage updated")!=std::string::npos);
    car=43;
    t.Tick();
    swap();
    car=0;
    t.Tick();
    swap();
    CHECK(swaps==1 && finishes==1 && logline.find("already")!=std::string::npos);
    car=43;
    t.Tick();
    character = 0xD058819Fu;
    check();
    CHECK(swaps == 1 && logline.find("Lucia") != std::string::npos);
    CHECK(t.Activate("veh.repair") && t.Activate("veh.clean") && t.Activate("veh.flip"));
    CHECK(repairs==1 && washes==1 && flips==1);
    // Check both transitions, including the reversed sense of visibility and population switches.
    auto toggle=[&](const char* id,const char* native,size_t slot,bool invert) {
        for (bool on : {true,false}) {
            hash=0;
            CHECK(t.Set(id,on));
            CHECK(hash==EngineHash(native) && bool(args.at(slot))==(invert?!on:on));
        }
    };
    toggle("veh.invisible","SET_ENTITY_VISIBLE",2,true);
    toggle("player.invisible","SET_ENTITY_VISIBLE",2,true);
    toggle("veh.engine","SET_VEHICLE_ENGINE_ON",2,false);
    toggle("veh.handbrake","SET_VEHICLE_HANDBRAKE",2,false);
    toggle("veh.interiorlight","SET_VEHICLE_INTERIORLIGHT",2,false);
    toggle("time.pause","PAUSE_CLOCK",0,false);
    toggle("world.notrains","SET_RANDOM_TRAINS",0,true);
    toggle("world.noboats","SET_RANDOM_BOATS",0,true);
    toggle("world.nocops","SET_CREATE_RANDOM_COPS",0,true);
    t.Find("time.scale")->f=.5f;
    CHECK(t.Set("time.holdscale",true) && hash==EngineHash("SET_TIME_SCALE"));
    CHECK(std::bit_cast<float>(u32(args[0]))==.5f);
    CHECK(t.Set("time.holdscale",false) && std::bit_cast<float>(u32(args[0]))==1.f);
    CHECK(t.Activate("weather.type") && hash==EngineHash("SET_WEATHER_TYPE"));
    CHECK(t.Activate("weather.random") && hash==EngineHash("SET_RANDOM_WEATHER_TYPE"));
    CHECK(t.Activate("weather.clear") && hash==EngineHash("CLEAR_WEATHER_TYPE_PERSIST"));
    for (int scenario=0; scenario<4; ++scenario) {
        car=43;
        t.Tick();
        swap();
        car=0;
        nearby=scenario!=0;
        entering=scenario==1;
        if (scenario==2) ++serial;
        if (scenario==3) character=0x072B3FF4u;
        t.Tick();
        swap();
        CHECK(logline.find("expired")!=std::string::npos && swaps==1 && finishes==1);
    }
    t.Activate("veh.repair");
    CHECK(repairs==1 && logline.ends_with("Enter a vehicle first"));
    CHECK(t.Activate("player.heal") && t.Activate("player.clearwanted") && t.Activate("time.plus1"));
    CHECK(heals==1 && clears==1 && hours==1);
    t.InitialPopulation(nullptr,nullptr,nullptr);
    t.InitialPopulation("101","-5","1");
    CHECK(!t.Find("world.holdtraffic")->on && t.Find("world.traffic")->f==1.f);
    t.InitialPopulation(nullptr,nullptr,"1");
    expectedTraffic=.5f;
    t.Refresh();
    t.Tick();
    CHECK(traffic==3 && !peds);
    CHECK(t.Set("world.holdtraffic",false));
    traffic=0;
    expectedTraffic=.9f;
    t.Find("world.traffic")->f=.9f;
    t.Tick();
    CHECK(!traffic && !peds);
    CHECK(t.Set("world.holdtraffic",true));
    int before=traffic;
    t.Tick();
    CHECK(traffic==before+3 && !peds);
    CHECK(t.Set("world.holdtraffic",false));
    t.Tick();
    CHECK(traffic==before+3 && !peds);
    traffic=0;
    peds=0;
    expectedTraffic=.37f;
    t.InitialPopulation("37","62",nullptr);
    t.Refresh();
    t.Tick();
    CHECK(traffic==3);
    CHECK(peds==1);
    CHECK(t.Find("world.peds")->f==.62f);
    CHECK(!t.Find("world.holdambient")->on && !t.settings.allowExperimental);
    t.Find("world.holdpeds")->on=false;
    t.Find("world.holdtraffic")->on=false;
    t.Tick();
    CHECK(traffic==3 && peds==1);
    t.InitialPopulation("100","100",nullptr);
    t.Tick();
    CHECK(traffic==3 && peds==1);
    t.InitialPopulation("80","60",nullptr);
    float manualTraffic=t.Find("world.traffic")->f;
    float manualPeds=t.Find("world.peds")->f;
    expectedTraffic=manualTraffic * .8f;
    auto beforeTraffic=traffic, beforePeds=peds;
    t.SqueezerPopulation(80);
    t.Tick();
    CHECK(traffic==beforeTraffic+3 && peds==beforePeds+1);
    CHECK(t.Find("world.traffic")->f==manualTraffic && t.Find("world.peds")->f==manualPeds);
    expectedTraffic=manualTraffic;
    t.SqueezerPopulation(100);
    t.Tick();
    CHECK(traffic==beforeTraffic+6 && peds==beforePeds+2);
    CHECK(!t.Find("player.model"));
    CHECK(!t.Find("spawn.deletepeds") && !t.Find("world.deletepeds"));
    CHECK(t.WithFeedback({}, {}).size() == 2);
    std::unordered_set<std::string> identifiers;
    for (const auto& f:t.Features()) {
        CHECK(!f.id.empty() && !f.label.empty() && identifiers.insert(f.id).second);
        if (t.Usable(f) && f.kind==trainer::Kind::Action) CHECK(f.run);
        if (t.Usable(f) && f.kind==trainer::Kind::Choice) CHECK(!f.options.empty());
    }
    if (argc==2) {
        std::ifstream input(argv[1]);
        std::unordered_set<std::string> bindings;
        for (std::string line;std::getline(input,line);) bindings.insert(line);
        CHECK(bindings.contains("PLAYER_PED_ID"));
        t.SetExists([&](const char* name){return bindings.contains(name);});
        t.Refresh();
        for (const auto& f:t.Features()) {
            std::cout << f.id << '\t' << (t.Usable(f)?"available":f.available?"locked":"unavailable")
                      << '\t' << t.Label(f) << '\t' << f.missing << '\n';
        }
    }
    char tmp[MAX_PATH]{};
    CHECK(GetTempPathA(MAX_PATH,tmp));
    std::string dir=std::string(tmp)+"yao-test-"+std::to_string(GetCurrentProcessId())+"\\";
    CHECK(CreateDirectoryA(dir.c_str(),nullptr));
    yao::Garage garage;
    CHECK(!garage.Load(dir));
    std::ofstream(dir+"garage-index.txt")<<"YAO1 "<<std::string(64,'a')<<" 10 Active car\n"
        <<std::string(64,'b')<<" Stored car\n";
    CHECK(garage.Load(dir) && garage.current==10 && garage.names.size()==1);
    CHECK(!garage.Pending());
    CHECK(t.LoadGarage(dir));
    character=0x072B3FF4; car=43; serial=equipped=10; tracked=9; service=100;
    t.Tick();
    shvi::ui::Menu collection("Garage");
    t.BuildMenu(collection);
    auto garageAction=[&](const char* label){
        for (auto& tab:collection.Root().Items()) if (tab.label=="Vehicle")
            for (auto& sub:tab.page->Items()) if (sub.label=="Car Garage")
                for (auto& item:sub.page->Items()) if (item.label==label) return item.onSelect();
        CHECK(false);
    };
    auto fix=[&]{garageAction("Remove tracker and fix stolen status");};
    garageAction("Save and Restart");
    CHECK(!saveRequests);
    fix();
    CHECK(!ownershipWrites && stolen);
    tracked=10;
    check();
    CHECK(!ownershipWrites && stolen);
    fix();
    CHECK(ownershipWrites==1 && !stolen && garage.Pending());
    std::string origin,target;
    u32 expected=0;
    std::ifstream(dir+"garage-request.txt")>>origin>>expected>>target;
    CHECK(expected==10 && target=="untrack");
    fix();
    CHECK(ownershipWrites==1);
    garageAction("Save and Restart");
    garageAction("Save and Restart");
    CHECK(saveRequests==1 && garage.Waiting());
    garageAction("Cancel pending change");
    CHECK(!garage.Pending() && !garage.Waiting());
    garage.Request(9,100);
    garage.Request(10,500);
    CHECK(!garage.Pending());
    garage.Request(10,1100);
    CHECK(garage.Pending());
    CHECK(garage.Cancel()=="Swap cancelled." && !garage.Pending());
    CHECK(!garage.RecordAddition(10) && garage.RecordAddition(11));
    CHECK(garage.Restart().find("Waiting")!=std::string::npos && garage.Waiting());
    CHECK(garage.Pending() && garage.Cancel()=="Swap cancelled." && !garage.Waiting());
    CHECK(DeleteFileA((dir+"garage-index.txt").c_str()) && RemoveDirectoryA(dir.c_str()));
    std::cout << "Trainer actions passed\n";
}

