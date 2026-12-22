// SPDX-License-Identifier: GPL-3.0-or-later
#include <shvi/ui.hpp>
#include "controller.hpp"
int main() {
    using namespace shvi::ui;
    Menu menu("Yao");
    yao::Pad pad;
    const auto name = L"Local\\YAO.Menu.PadCapture." + std::to_wstring(GetCurrentProcessId());
    HANDLE reader = CreateEventW(nullptr, TRUE, FALSE, name.c_str());
    if (!reader) return 25;
    {
        yao::PadCapture capture;
        if (!capture.Available() || WaitForSingleObject(reader,0) != WAIT_TIMEOUT) return 26;
        // Keyboard open, no connected pad, navigation and close.
        menu.Handle(Action::Open);
        capture.Update(menu.IsOpen());
        if (WaitForSingleObject(reader,0) != WAIT_OBJECT_0) return 27;
        if (pad.Read(std::nullopt,menu.IsOpen(),1) != Action::None) return 28;
        capture.Update(menu.IsOpen());
        if (WaitForSingleObject(reader,0) != WAIT_OBJECT_0) return 29;
        menu.Handle(Action::Open);
        capture.Update(menu.IsOpen());
        if (WaitForSingleObject(reader,0) != WAIT_TIMEOUT) return 30;
        capture.Update(true);
    }
    if (WaitForSingleObject(reader,0) != WAIT_TIMEOUT) return 31;
    CloseHandle(reader);
    yao::PadCapture capture;
    int choice=0;
    auto& page=menu.AddPage("Profile");
    menu.Root().Submenu("Profile",page);
    page.Section("Character");
    page.Choice("Level",&choice,{"A","B","C"});
    bool frozen=false;
    page.Toggle("Freeze",&frozen);
    auto press=[&](unsigned bits,ULONGLONG t) {
        menu.Handle(pad.Read(yao::Pad::Sample{bits,0},menu.IsOpen(),t));
        capture.Update(menu.IsOpen());
    };
    constexpr unsigned chord = XINPUT_GAMEPAD_B | XINPUT_GAMEPAD_DPAD_LEFT;
    press(1,0); if(menu.IsOpen())return 1;
    press(257,1); if(menu.IsOpen())return 8;
    press(0,2); press(0x304,2); press(0x104,3); press(0x204,4); press(0x300,5);
    if(menu.IsOpen())return 9;
    press(8192,5); press(chord,6); press(chord,700);press(0,701);
    press(4096,710);press(0,711);
    if(!menu.IsOpen() || menu.Path().size()!=2)return 2;
    press(8,720);press(8,800);if(choice!=1)return 3;
    press(8,1070);if(choice!=2)return 4;
    press(2,1090);press(4096,1100);press(4096,1120);
    if(!frozen)return 5;
    press(8192,1200);if(menu.Path().size()!=2)return 6;
    press(0,1220);if(menu.Path().size()!=1)return 37;press(8192,1300);press(0,1310);
    if (menu.IsOpen()) return 7;

    // Neither stick may stand in for the physical D-pad, including extremes
    // in both directions of the camera stick. Do not modify raw look values.
    for (auto x : {-32768,0,32767}) for (auto y : {-32768,0,32767}) {
        XINPUT_GAMEPAD raw{};
        raw.wButtons = XINPUT_GAMEPAD_LEFT_SHOULDER | XINPUT_GAMEPAD_RIGHT_SHOULDER;
        raw.sThumbRX = raw.sThumbLX = static_cast<SHORT>(x);
        raw.sThumbRY = raw.sThumbLY = static_cast<SHORT>(y);
        const auto sample = yao::Pad::FromXInput(raw);
        if (sample.buttons != raw.wButtons || raw.sThumbRY != y || raw.sThumbRX != x) return 10;
        if (pad.Read(sample, false, 2000) != Action::None) return 11;
    }
    const auto shoulders = [](int i){ return i == 9 || i == 10; };
    const auto shortcut = [](int i){ return i == 1 || i == 13; };
    if (pad.Read(yao::Pad::FromSdl(shoulders, -32768, -32768), false, 2001) != Action::None) return 12;
    if (yao::Pad::FromSdl(shoulders,0,-32768).navigation != XINPUT_GAMEPAD_DPAD_UP) return 13;
    const auto toggle = yao::Pad::FromSdl(shortcut,0,0);
    if (toggle.buttons != chord || pad.Read(toggle,false,2010) != Action::Open) return 14;
    if (pad.Read(toggle,true,4010) != Action::None) return 15;
    // Releasing B must not move a selection or retrigger the chord.
    if (pad.Read(yao::Pad::Sample{4,0},true,5000) != Action::None) return 16;
    if (pad.Read(toggle,true,5500) != Action::None) return 17;
    if (pad.Read(yao::Pad::Sample{0x300,0},true,5510) != Action::None) return 18;
    if (pad.Read(toggle,true,5520) != Action::Open) return 19;
    press(0,6000); press(chord,6010);
    if (!menu.IsOpen()) return 20;
    reader = OpenEventW(SYNCHRONIZE,FALSE,name.c_str());
    if (!reader || WaitForSingleObject(reader,0) != WAIT_OBJECT_0) return 32;
    menu.Handle(pad.Read(std::nullopt,true,6020));
    capture.Update(menu.IsOpen());
    if (WaitForSingleObject(reader,0) != WAIT_TIMEOUT) return 33;
    CloseHandle(reader);
    if (menu.IsOpen()) return 21;
    press(chord,6030);
    if (menu.IsOpen()) return 22;
    // A keyboard-opened menu is independent of controller presence.
    if (pad.Read(std::nullopt,true,6040) != Action::None) return 23;
    if (pad.Read(yao::Pad::FromSdl(shoulders,-30000,0),true,6050) != Action::Left) return 24;
    yao::FlightShortcut flight;
    int toggles=0;
    bool flying=false;
    auto pollFlight=[&](std::optional<yao::Pad::Sample> s,bool allowed,ULONGLONG t) {
        if (flight.Read(s,allowed,t)) {++toggles;flying=!flying;}
    };
    const yao::Pad::Sample a{XINPUT_GAMEPAD_A,0},release{0,0};
    pollFlight(release,true,7000);
    pollFlight(a,true,7010); pollFlight(release,true,7070); pollFlight(a,true,7200);
    if (toggles || flying) return 42;
    flight.enabled=true;
    pollFlight(release,true,8000);
    pollFlight(a,true,8050); pollFlight(release,true,8110);
    if (toggles || flying) return 34;
    pollFlight(a,true,8240); pollFlight(a,true,8280); pollFlight(release,true,8320);
    if (toggles!=1 || !flying) return 35;
    pollFlight(a,true,8500); pollFlight(release,true,8560); pollFlight(a,true,8690); pollFlight(release,true,8700);
    if (toggles!=2 || flying) return 36;
    // Holds, slow taps, menu interactions and controller loss must not toggle.
    pollFlight(a,true,8800); pollFlight(a,true,9110); pollFlight(release,true,9120);
    pollFlight(a,true,9160); pollFlight(release,true,9200);
    pollFlight(a,true,9640); pollFlight(release,true,9650);
    pollFlight(a,false,9660); pollFlight(a,true,9680); pollFlight(release,true,9700);
    pollFlight(a,true,9750); pollFlight(release,true,9800);
    pollFlight(std::nullopt,true,9810);
    pollFlight(a,true,9850); pollFlight(release,true,9890);
    if (toggles!=2) return 37;
    auto sdlA=yao::Pad::FromSdl([](int i){return i==0;},0,0);
    pollFlight(sdlA,true,10000); pollFlight(release,true,10060); pollFlight(sdlA,true,10280);
    if (toggles!=3 || !flying) return 38;
    pollFlight(release,true,10300);
    pollFlight(a,true,10600); pollFlight(release,true,10830); pollFlight(a,true,11020);
    if (toggles!=4 || flying) return 39;
    auto half=yao::Pad::Stick(0,0,20308);
    auto diag=yao::Pad::Stick(0,-32768,32767);
    if (std::abs(half.forward-.5f)>.01f || half.side || yao::Pad::Stick(0,5000,5000).forward) return 40;
    if (std::abs(std::hypot(diag.side,diag.forward)-1.f)>.001f || diag.side>=0) return 41;
    return 0;
}
