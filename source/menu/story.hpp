// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include <cmath>
#include <optional>
namespace yao {
namespace player=shvi::nativedb::PLAYER;
using shvi::native_exists;
using shvi::sdk::EngineHash;
using shvi::invoke;
using shvi::ui::Page;
struct Record { float value; int condition; };
inline bool Same(Record a,Record b) {
    return a.condition==b.condition && std::abs(a.value-b.value)<0.001f;
}
struct Story {
    static constexpr unsigned ids[]={0x257E5BAC,0x2FE5AF54};
    static constexpr Record levels[]={{4,0},{-26,0},{-56,0},{-86,0},{-86,3}};
    static constexpr const char* names[]={"Professional","Hardened","Violent","Psychopath","Irredeemable"};
    struct Character {
        bool freeze=false;
        int choice=0;
        std::optional<Record> saved,locked;
        std::optional<int> previousCash;
    } people[2];
    static constexpr int limit=20000;
    int current=-1, original=0;
    std::string typed;
    ULONGLONG lastMove=0,holdStart=0;
    int direction=0;
    bool initializing=false;
    Page* profile=nullptr;
    Page* wallet=nullptr;
    std::string feedback="Left / right changes the level";
    std::string cashNote="Type a balance or use left / right";
    ULONGLONG refresh=0,started=0;
    int pending=-1,owner=-1;
    static int Active() {
        if (!native_exists("VI_GET_PLAYER_CHARACTER_HASH") || !native_exists("GET_PLAYER_INDEX") ||
            !native_exists("IS_SCREEN_FADED_IN") || !trainer::A::IS_SCREEN_FADED_IN()) return -1;
        auto id=static_cast<unsigned>(player::VI_GET_PLAYER_CHARACTER_HASH(player::GET_PLAYER_INDEX()));
        // The active model and the profile key use different hashes.
        return id==0x072B3FF4u?0:id==0xD058819Fu?1:-1;
    }
    static bool Available() {
        return native_exists("_0xDBC5FD94E329B1B7") && native_exists("_0x4FA3A918D3A62600") &&
            native_exists("_0x8E7E5529D775CC9F") && native_exists("_0xB99BA0E3611EFFBB") &&
            native_exists("_0x6FD083FFCF8D1155");
    }
    static std::optional<Record> Read(int i) {
        if (i<0 || i>1 || !Available()) return {};
        Record r{player::_0xDBC5FD94E329B1B7(ids[i]),player::_0x8E7E5529D775CC9F(ids[i])};
        if (!std::isfinite(r.value) || r.condition<0 || r.condition>3) return {};
        return r;
    }
    static int Band(int i,Record r) {
        if (r.condition==3) return 4;
        if (r.condition) return 3;
        switch (player::_0x6FD083FFCF8D1155(ids[i])) {
            case 7:return 0; case 5:return 1; case 4:return 2; case 2:return 3;
            default:return -1;
        }
    }
    static bool Write(int i,Record r) {
        if (i<0 || Active()!=i || !Available()) return false;
        if (!r.condition) player::_0xB99BA0E3611EFFBB(ids[i],0);
        player::_0x4FA3A918D3A62600(ids[i],r.value);
        if (r.condition) player::_0xB99BA0E3611EFFBB(ids[i],r.condition);
        auto check=Read(i);
        return check && Same(*check,r);
    }
    void Apply(bool undo) {
        refresh=0;
        auto old=Read(current);
        if (!old || Active()!=current) { feedback="No active story profile"; return; }
        auto& c=people[current];
        if (undo && !c.saved) { feedback="No edit to undo"; return; }
        auto next=undo?*c.saved:levels[c.choice];
        if (!Write(current,next)) { Write(current,*old); c.freeze=false; feedback="Change rejected"; return; }
        if (undo) { c.saved.reset(); c.freeze=false; }
        else if (!c.saved) c.saved=old;
        if (c.freeze) c.locked=next;
        feedback=undo?"Original profile restored":"Profile applied";
        trainer::Trainer::Log("Yao Menu: "+feedback+" verified score "+std::to_string(next.value));
        refresh=0;
    }
    static int Cash() {
        if (!native_exists("VI_CASH")) return -1;
        auto v=invoke<std::int64_t>(EngineHash("VI_CASH"),0);
        return v<0 || v>99999999 ? -1 : int(v);
    }
    void Request(int n) {
        refresh=0;
        if (n<0 || n>limit) { cashNote="Enter $0 to $20,000"; return; }
        if (current<0 || current!=Active() || !native_exists("YAO_SET_WALLET")) {
            cashNote="Wallet unavailable"; return;
        }
        const int before=Cash();
        if (before<0) { cashNote="Wallet unavailable"; return; }
        if (pending<0 || owner!=current) {
            if (before==n) { cashNote="Balance already matches"; return; }
            owner=current;
            original=before;
            started=GetTickCount64();
            initializing=false;
        }
        pending=n;
        cashNote="Checking wallet...";
        StepCash(GetTickCount64());
    }
    void StepCash(ULONGLONG now) {
        if (pending<0) return;
        auto finish=[this](std::string message){
            cashNote=message;
            trainer::Trainer::Log("Yao Menu: "+message);
            pending=-1;
            refresh=0;
        };
        if (Active()!=owner) { finish("Character changed"); return; }
        int before=Cash();
        if (now-started>4500 || before<0) { finish("Could not verify wallet"); return; }
        if (initializing && !before) return;
        // Ask for the story thread first. Never issue a second starter item.
        const bool fallback=now-started>=750;
        if (before!=pending) {
            auto code=invoke<std::int64_t>(EngineHash("YAO_SET_WALLET"),static_cast<std::int64_t>(pending),fallback);
            if (code==-3) return;
            if (code==-8 && !before && pending && !initializing && native_exists("VI_GIVE_ITEM")) {
                int result=invoke<int>(EngineHash("VI_GIVE_ITEM"),0x7C407083u,1,fallback);
                if (result==3) return;
                if (result!=1) { finish("Wallet could not be opened"); return; }
                initializing=true;
                return;
            }
            if (code<0 || Cash()!=pending) { finish("Wallet change refused"); return; }
        }
        if (original!=pending) {
            auto& undo=people[owner].previousCash;
            if (original<=limit) undo=original;
            else undo.reset();
        }
        finish("Wallet verified $"+std::to_string(pending));
    }
    bool Number(shvi::ui::Menu& menu,unsigned key) {
        if (!menu.IsOpen() || &menu.Current()!=wallet || current<0 || menu.Cursor()!=1) return false;
        int digit=key>='0' && key<='9'?int(key-'0'):key>=0x60 && key<=0x69?int(key-0x60):-1;
        if (digit<0) return false;
        if (typed=="0") typed.clear();
        if (typed.size()<5) typed+=char('0'+digit);
        else typed="20000";
        if (typed.size()==5 && typed>"20000") typed="20000";
        cashNote="Enter to set   /   Backspace to erase";
        refresh=0;
        return true;
    }
    bool Handle(shvi::ui::Menu& menu,shvi::ui::Action a) {
        using shvi::ui::Action;
        if (!menu.IsOpen() || &menu.Current()!=wallet || current<0 || menu.Cursor()!=1) return false;
        if (!typed.empty()) {
            if (a==Action::Back) {
                typed.pop_back();
                if (typed.empty()) cashNote="Type a balance or use left / right";
                refresh=0;
                return true;
            }
            if (a==Action::Select) { int value=std::stoi(typed);typed.clear();Request(value);return true; }
            typed.clear();refresh=0;
        }
        if (a!=Action::Left && a!=Action::Right) { direction=0;return false; }
        const int sign=a==Action::Right?1:-1;
        const auto now=GetTickCount64();
        if (direction!=sign || now-lastMove>420) holdStart=now;
        lastMove=now;
        direction=sign;
        const auto elapsed=now-holdStart;
        int step=elapsed<500?1:elapsed<1100?10:elapsed<1900?100:1000;
        int value=pending>=0?pending:Cash();
        if (value>=0) Request(std::clamp(value+sign*step,0,limit));
        return true;
    }
    void Build(shvi::ui::Menu& menu) {
        profile=&menu.AddPage("Criminal profile");
        wallet=&menu.AddPage("Cash on hand");
        menu.Root().Submenu("Criminal profile",*profile).Hint("Story level and freeze   |   A select   B back");
        menu.Root().Submenu("Cash on hand",*wallet).Hint("Set the wallet balance without changing the bank");
        refresh=0;
    }
    void Tick(bool open) {
        auto now=GetTickCount64();
        StepCash(now);
        if (!open) {typed.clear();direction=0;}
        if ((!open && !people[0].freeze && !people[1].freeze) || now<refresh) return;
        refresh=now+300;
        int i=Active();
        auto r=Read(i);
        if(current!=i) {
            current=i;
            typed.clear();
            direction=0;
            if(i>=0) {
                cashNote="Type a balance or use left / right";
                if(r)people[i].choice=std::max(0,Band(i,*r));
            }
        }
        if(i>=0 && people[i].freeze && r) {
            auto& c=people[i];
            if(c.locked && !Same(*c.locked,*r)) {
                if(!Write(i,*c.locked)){c.freeze=false;feedback="Freeze stopped. Check profile";}
                r=Read(i);
            }
        }
        if(!open || !profile || !wallet)return;
        *profile=Page("Criminal profile");
        *wallet=Page("Cash on hand");
        if(i<0){profile->Button("Waiting for story character",[]{});wallet->Button("Waiting for story character",[]{});return;}
        auto& c=people[i];
        std::string who=i?"Lucia":"Jason";
        if(r) {
            int band=Band(i,*r);
            profile->Section(who+"   /   "+(band<0?"No record":names[band]));
            if (band>=0) c.choice=band;
            profile->Choice("Level",&c.choice,{names,names+5},[this]{Apply(false);}).Hint("Left / right changes the active profile immediately");
            profile->Toggle("Freeze criminal profile",&c.freeze,[this,i]{
                auto& person=people[i];
                person.locked=Read(i);
                if(!person.locked)person.freeze=false;
                feedback=person.freeze?"Current profile locked":"Profile unlocked";
                refresh=0;
            }).Hint("Hold this character's current level and score");
            profile->Button("Undo profile edits",[this]{Apply(true);}).Hint("Restore this session's starting profile");
            profile->Section(feedback);
        } else profile->Button("Profile not available",[]{});
        const int balance=Cash();
        if(balance<0 || !native_exists("YAO_SET_WALLET")){wallet->Button("Wallet unavailable",[]{});return;}
        wallet->Section(who+"   /   $"+std::to_string(balance));
        auto display=typed.empty()?std::to_string(pending>=0?pending:balance):typed;
        wallet->Button("Balance   <  $"+display+"  >",[]{}).Hint("Type 0-20000 then Enter, or hold left / right");
        for (int value:{1000,5000,20000})
            wallet->Button("Set $"+std::to_string(value),[this,value]{Request(value);}).Hint("Replaces cash on hand immediately");
        wallet->Button("Undo last change",[this,i]{
            if (people[i].previousCash) Request(*people[i].previousCash);
            else {cashNote="No balance to restore"; refresh=0;}
        });
        wallet->Section(cashNote);
    }
};
}
