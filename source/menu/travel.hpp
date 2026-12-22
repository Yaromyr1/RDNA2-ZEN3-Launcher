// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include <optional>
namespace yao {
struct Travel {
    struct Point { float x,y,z,heading; };
    struct Destination { const char* name; Point point; };
    static constexpr Destination destinations[]={
        {"Vice Beach",{1866,1325,4.6f,110}},
        {"Port Gellhorn",{-6374,3946,18.3f,185}},
        {"Downtown west",{-679,-282,3,270}},
        {"Downtown east",{-530,-52,3.4f,40}},
        {"Vice north",{-172.68f,1051.72f,7.75f,130}},
        {"Vice east",{1755.66f,-158.68f,5,70}},
        {"Vice south",{-1206.41f,-1910.61f,4.8f,50}},
        {"Vice west",{-2158.79f,-922.13f,11.1f,90}},
        {"Central north",{-3020.6f,3958.18f,28,155}},
        {"West",{-6639,845,4,200}},
        {"Keys",{-2065,-5654,4.5f,220}},
        {"West Keys",{-3172.53f,-6659.04f,4.2f,95}}
    };
    std::optional<Point> previous;
    std::string status="Choose a destination";
    shvi::ui::Page* page=nullptr;
    bool dirty=false;
    void Go(Point target, const char* name) {
        namespace A=trainer::A;
        dirty=true;
        for (const auto key:{"START_PLAYER_TELEPORT","GET_PLAYER_INDEX","IS_PLAYER_TELEPORT_ACTIVE",
                            "PLAYER_PED_ID","GET_ENTITY_COORDS","GET_ENTITY_HEADING","IS_SCREEN_FADED_IN"})
            if (!shvi::native_exists(key)) {status="Travel unavailable";return;}
        auto ped=A::PLAYER_PED_ID();
        if (!trainer::Valid(ped) || !A::IS_SCREEN_FADED_IN() || A::IS_PLAYER_TELEPORT_ACTIVE()) {
            status="Wait for the current scene to finish";
            return;
        }
        auto pos=A::GET_ENTITY_COORDS(ped,true);
        float heading=A::GET_ENTITY_HEADING(ped);
        if (!std::isfinite(pos.x) || !std::isfinite(pos.y) || !std::isfinite(pos.z) || !std::isfinite(heading)) {
            status="Position unavailable";
            return;
        }
        previous=Point{pos.x,pos.y,pos.z,heading};
        A::START_PLAYER_TELEPORT(A::GET_PLAYER_INDEX(),trainer::V(target.x,target.y,target.z),
                                 target.heading,false,false,false,false,false,false);
        status=std::string("Travel requested - ")+name;
        trainer::Trainer::Log("Yao Menu: "+status);
    }
    void Build(shvi::ui::Menu& menu) {
        page=&menu.AddPage("Quick travel");
        menu.Root().Submenu("Quick travel",*page).Hint("Named destinations and last departure point");
        dirty=true;
        Refresh();
    }
    void Refresh() {
        if (!dirty) return;
        dirty=false;
        *page=shvi::ui::Page("Quick travel");
        page->Section(status);
        for (const auto& d:destinations)
            page->Button(d.name,[this,d]{Go(d.point,d.name);}).Hint("Stream the area and teleport");
        page->Button("Return to departure point",[this]{
            if (previous) Go(*previous,"Departure point");
            else {status="Use quick travel first";dirty=true;}
        }).Hint("Go back to where your last quick trip started");
    }
};
}

