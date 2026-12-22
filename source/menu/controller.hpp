// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include <windows.h>
#include <Xinput.h>
#pragma comment(lib, "xinput9_1_0.lib")
#include <optional>
#include <cmath>
#include <algorithm>
#include <string>

namespace yao {
using Action = shvi::ui::Action;

// The runtime polls this manual-reset event before exposing controller state
// to the game. Menu input itself remains on the independent XInput/SDL path.
class PadCapture {
    HANDLE event = nullptr;
    bool active = false;
public:
    PadCapture() {
        auto name = L"Local\\YAO.Menu.PadCapture." + std::to_wstring(GetCurrentProcessId());
        event = CreateEventW(nullptr, TRUE, FALSE, name.c_str());
        if (event) ResetEvent(event);
    }
    PadCapture(const PadCapture&) = delete;
    PadCapture& operator=(const PadCapture&) = delete;
    ~PadCapture() {
        if (event) {
            ResetEvent(event);
            CloseHandle(event);
        }
    }
    bool Available() const { return event != nullptr; }
    void Update(bool open) {
        if (!event || open == active) return;
        if (open ? SetEvent(event) : ResetEvent(event)) active = open;
    }
};

struct Pad {
    struct Sample {
        unsigned buttons;
        unsigned navigation;
        float side=0,forward=0;
    };
    static constexpr unsigned chord =
        XINPUT_GAMEPAD_B | XINPUT_GAMEPAD_DPAD_LEFT;
    static constexpr unsigned arrows =
        XINPUT_GAMEPAD_DPAD_UP | XINPUT_GAMEPAD_DPAD_DOWN | XINPUT_GAMEPAD_DPAD_LEFT | XINPUT_GAMEPAD_DPAD_RIGHT;
    unsigned previous = 0, held = 0;
    ULONGLONG repeat = 0, poll = 0;
    DWORD slot = 4;
    bool waitForLeftRelease = false;
    bool controllerOpened = false, backPending = false;

    // Keep menu navigation separate from the physical shortcut. Never map
    // right-stick look to menu buttons, even with a bumper held.
    static unsigned Navigation(int x, int y) {
        return (x < -19000 ? XINPUT_GAMEPAD_DPAD_LEFT : x > 19000 ? XINPUT_GAMEPAD_DPAD_RIGHT : 0)
             | (y > 19000 ? XINPUT_GAMEPAD_DPAD_UP : y < -19000 ? XINPUT_GAMEPAD_DPAD_DOWN : 0);
    }
    static Sample Stick(unsigned buttons,int x,int y) {
        Sample sample{buttons,Navigation(x,y)};
        const float radius=std::hypot(float(x),float(y));
        constexpr float dead=7849.f;
        if (radius>dead) {
            const float scale=std::min(1.f,(radius-dead)/(32767.f-dead))/radius;
            sample.side=x*scale;
            sample.forward=y*scale;
        }
        return sample;
    }
    static Sample FromXInput(const XINPUT_GAMEPAD& p) {
        return Stick(p.wButtons,p.sThumbLX,p.sThumbLY);
    }
    template<class Button>
    static Sample FromSdl(Button button, int x, int y) {
        // SDL_GAMEPAD_BUTTON_* ordinals, with positive Y pointing down.
        unsigned bits = (button(0) ? XINPUT_GAMEPAD_A : 0) | (button(1) ? XINPUT_GAMEPAD_B : 0)
                      | (button(9) ? XINPUT_GAMEPAD_LEFT_SHOULDER : 0) | (button(10) ? XINPUT_GAMEPAD_RIGHT_SHOULDER : 0)
                      | (button(11) ? XINPUT_GAMEPAD_DPAD_UP : 0) | (button(12) ? XINPUT_GAMEPAD_DPAD_DOWN : 0)
                      | (button(13) ? XINPUT_GAMEPAD_DPAD_LEFT : 0) | (button(14) ? XINPUT_GAMEPAD_DPAD_RIGHT : 0);
        return Stick(bits,x,-y);
    }
    // XInput reports the same button positions on Xbox and translated pads.
    std::optional<Sample> Buttons(ULONGLONG now) {
        DWORD owner = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &owner);
        if (owner != GetCurrentProcessId()) return std::nullopt;
        XINPUT_STATE state{};
        if (slot < 4 && XInputGetState(slot,&state) != ERROR_SUCCESS) slot = 4;
        if (slot >= 4 && now >= poll) {
            poll=now+1000;
            for (DWORD i=0;i<4;++i) if (XInputGetState(i,&state)==ERROR_SUCCESS) { slot=i; break; }
        }
        if (slot<4) return FromXInput(state.Gamepad);
        return SdlButtons(now);
    }

    // Use the SDL3 instance already running in the host for native DualSense pads.
    std::optional<Sample> SdlButtons(ULONGLONG now) {
        auto lib=GetModuleHandleW(L"SDL3.dll");
        if (!lib) return std::nullopt;
        static auto ids=reinterpret_cast<unsigned*(*)(int*)>(GetProcAddress(lib,"SDL_GetGamepads"));
        static auto release=reinterpret_cast<void(*)(void*)>(GetProcAddress(lib,"SDL_free"));
        static auto open=reinterpret_cast<void*(*)(unsigned)>(GetProcAddress(lib,"SDL_OpenGamepad"));
        static auto close=reinterpret_cast<void(*)(void*)>(GetProcAddress(lib,"SDL_CloseGamepad"));
        static auto connected=reinterpret_cast<bool(*)(void*)>(GetProcAddress(lib,"SDL_GamepadConnected"));
        static auto button=reinterpret_cast<bool(*)(void*,int)>(GetProcAddress(lib,"SDL_GetGamepadButton"));
        static auto axis=reinterpret_cast<short(*)(void*,int)>(GetProcAddress(lib,"SDL_GetGamepadAxis"));
        if (!ids || !release || !open || !close || !connected || !button || !axis) return std::nullopt;
        static void* pad=nullptr;
        static ULONGLONG next=0;
        if (pad && !connected(pad)) { close(pad); pad=nullptr; }
        if (!pad && now>=next) {
            next=now+1000;
            int n=0;
            auto list=ids(&n);
            if (list && n>0) pad=open(list[0]);
            if (list) release(list);
        }
        if (!pad) return std::nullopt;
        return FromSdl([](int i){ return button(pad,i); }, axis(pad,0), axis(pad,1));
    }
    Action Read(std::optional<Sample> sample, bool open, ULONGLONG now) {
        if (!open) { controllerOpened = false; backPending = false; }
        if (!sample) {
            // Focus loss or unplug must not leave the game behind a controller menu.
            previous = held = 0; backPending = false;
            waitForLeftRelease = true;
            const bool close = controllerOpened;
            controllerOpened = false;
            return close ? Action::Open : Action::None;
        }
        const unsigned bits = sample->buttons;
        const unsigned pressed = bits & ~previous;
        previous = bits;
        if (!(bits & XINPUT_GAMEPAD_DPAD_LEFT)) waitForLeftRelease = false;
        if (!waitForLeftRelease && (bits & chord) == chord) {
            waitForLeftRelease = true;
            backPending = false;
            controllerOpened = !open;
            held = 0;
            return Action::Open;
        }
        if (!open || waitForLeftRelease) return Action::None;
        // Commit Back on release so holding B before Left does not navigate away.
        if (pressed & XINPUT_GAMEPAD_B) backPending = true;
        if (backPending && !(bits & XINPUT_GAMEPAD_B)) {
            backPending = false;
            return Action::Back;
        }
        if (pressed & XINPUT_GAMEPAD_A) return Action::Select;
        const unsigned move = (bits & arrows) | sample->navigation;
        if (!move) { held=0; return Action::None; }
        if (move==held && now<repeat) return Action::None;
        repeat=now+(move==held ? 110 : 350);
        held=move;
        return move&1 ? Action::Up : move&2 ? Action::Down : move&4 ? Action::Left : Action::Right;
    }
};

// Does not consume or rewrite A: a single press and a held press still
// reach their ordinary gameplay or flight-control path.
class FlightShortcut {
    bool wasDown=false,armed=false,waitForNeutral=true;
    ULONGLONG firstDown=0;
public:
    bool enabled=false;  // Per session, independent of the Flight toggle.
    static bool ADown(const std::optional<Pad::Sample>& sample) {
        return sample && (sample->buttons&XINPUT_GAMEPAD_A);
    }
    bool Tracking(const std::optional<Pad::Sample>& sample) const {
        return armed || (!wasDown && ADown(sample));
    }
    bool Read(const std::optional<Pad::Sample>& sample,bool available,ULONGLONG now) {
        if (!enabled || !sample || !available) {
            wasDown=armed=false;
            waitForNeutral=true;
            return false;
        }
        const bool down=ADown(sample);
        if (waitForNeutral) {
            if (!down) waitForNeutral=false;
            return false;
        }
        const auto elapsed=now-firstDown;
        if (armed && (elapsed>450 || (!down && wasDown && elapsed>260))) armed=false;
        if (wasDown==down) return false;
        wasDown=down;
        if (!down) return false;
        if (armed) {
            armed=false;
            return true;
        }
        armed=true;
        firstDown=now;
        return false;
    }
};
}
