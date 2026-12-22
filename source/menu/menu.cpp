// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from the ScriptHook VI sample trainer by modpapi and contributors.
#include "trainer.hpp"

#include <shvi/platform.h>
#include <shvi/vi_ui.hpp>

#include <atomic>
#include <chrono>
#include <fstream>
#include <memory>
#include <mutex>
#include <vector>
#include "controller.hpp"
#include "story.hpp"
#include "travel.hpp"
#include "punch.hpp"
#include "flight.hpp"
#include "trainer-actions.hpp"

namespace {

constexpr char kTitle[] = "Yao Menu";
constexpr std::uint32_t kBackslash = 0xDC;  // VK_OEM_5 on the US keyboard.

shvi::ui::KeyMap KeyBindings() {
    shvi::ui::KeyMap keys;
    keys.open = {kBackslash};
    return keys;
}

// Preserve ordering between number entry and Enter on a slow frame.
const auto keys=KeyBindings();
std::mutex keyMutex;
std::vector<std::uint32_t> pendingKeys;
std::atomic<int> forward{0}, backward{0}, leftKey{0}, rightKey{0}, rise{0}, descend{0};

void OnKey(std::uint32_t key, int down, void*) {
    if (key == 'W' || key == shvi::ui::vk::Numpad9) forward = down ? 1 : 0;
    if (key == 'S' || key == shvi::ui::vk::Numpad3) backward = down ? 1 : 0;
    if (key=='A') leftKey=down!=0;
    if (key=='D') rightKey=down!=0;
    if (key==VK_SPACE) rise=down!=0;
    if (key==VK_CONTROL || key==VK_LCONTROL || key==VK_RCONTROL) descend=down!=0;
    if (!down) return;
    if (keys.Map(key)==shvi::ui::Action::None && !(key>='0' && key<='9') && !(key>=0x60 && key<=0x69)) return;
    std::lock_guard lock(keyMutex);
    if (pendingKeys.size()<64) pendingKeys.push_back(key);
}

shvi::ui::Style MenuStyle() {
    shvi::ui::Style style;
    style.maxVisible = 16;
    style.accent = {227, 27, 35, 255};
    style.header = {11, 11, 13, 255};
    style.sub = {27, 27, 31, 255};
    style.background = {27, 27, 31, 250};
    style.highlight = style.accent;
    style.section = style.header;
    style.footer = style.header;
    style.text = style.title = style.textSelected = {255, 255, 255, 255};
    style.textDim = style.subText = style.hint = {208, 208, 212, 255};
    style.sectionText = style.accent;
    style.switchOn = style.accent;
    style.switchOff = {64, 64, 70, 255};
    return style;
}

void ScriptMain(void*) {
    using namespace shvi;
    yao::Trainer trainer;
    yao::Pad pad;
    yao::FlightShortcut flightShortcut;
    yao::PadCapture capture;
    if (!capture.Available()) api()->log("Yao Menu: pad capture event unavailable. Using native controls only.");
    yao::Story story;
    yao::Travel travel;
    yao::Punch punch;
    yao::Flight flight;
    const auto style = MenuStyle();
    vi::EngineBackend backend;
    char directory[1024]{};
    shvi_mod_data_dir(directory, sizeof(directory));
    if (const char* path=std::getenv("YAO_GARAGE_DIR");path && *path)
        trainer.LoadGarage(path);
    const std::string userModels = std::string(directory) + "trainer_models.txt";
    std::vector<std::string> models;
    for (const auto& path : {std::string(directory) + "trainer_vehicle_catalog.txt", userModels}) {
        std::ifstream file(path);
        for (std::string line; std::getline(file, line);) {
            if (const auto last = line.find_last_not_of(" \r\t"); last != std::string::npos) {
                line.resize(last + 1);
                models.push_back(std::move(line));
            }
        }
    }
    trainer.SetModelList(models);
    trainer.SetModelFile(userModels);
    trainer.InitialPopulation(std::getenv("YAO_TRAFFIC_DENSITY"),
                              std::getenv("YAO_NPC_DENSITY"), std::getenv("YAO_HALF_TRAFFIC"));

    const char* squeezerPopulation = std::getenv("YAO_SQUEEZER_POPULATION");
    const bool controlPopulation = squeezerPopulation && std::string_view(squeezerPopulation) == "1";
    auto populationAt = std::chrono::steady_clock::time_point{};
    auto menu = std::make_unique<ui::Menu>(kTitle);
    auto refreshAt = std::chrono::steady_clock::time_point{};
    int lastUsable = -1, lastGarage = -1;
    auto garageAt=refreshAt;
    bool lastExperimental = trainer.settings.allowExperimental;
    api()->log("Yao Menu ready. Backslash or B / Circle + D-pad Left opens the menu.");
    std::vector<std::uint32_t> events;
    for (;;) {
        const auto now = std::chrono::steady_clock::now();
#if defined(_WIN32)
        if (controlPopulation && now >= populationAt) {
            populationAt = now + std::chrono::milliseconds(250);
            char scale[5]{};
            const auto size = GetEnvironmentVariableA("YAO_SQUEEZER_POPULATION_SCALE", scale, sizeof(scale));
            if (size > 0 && size < sizeof(scale)) {
                int percent{};
                const auto [end, error] = std::from_chars(scale, scale + size, percent);
                trainer.SqueezerPopulation(error == std::errc{} && end == scale + size ? percent : 100);
            } else {
                trainer.SqueezerPopulation(100);
            }
        }
#endif
        if (menu->IsOpen() && now>=garageAt) {
            garageAt=now+std::chrono::milliseconds(200);
            const int garage=trainer.GarageState();
            if (garage!=lastGarage) { lastGarage=garage; lastUsable=-1; }
        }
        if (lastUsable<0 || (menu->IsOpen() && now >= refreshAt) || lastExperimental != trainer.settings.allowExperimental) {
            refreshAt = now + std::chrono::seconds(2);
            trainer.GarageFeedback();
            trainer.Refresh();
            int usable = 0;
            for (const auto& feature : trainer.Features()) usable += trainer.Usable(feature);
            if (usable != lastUsable || lastExperimental != trainer.settings.allowExperimental) {
                const auto path = menu->Path();
                const bool open = menu->IsOpen();
                menu = std::make_unique<ui::Menu>(kTitle);
                story.Build(*menu);
                travel.Build(*menu);
                trainer.BuildMenu(*menu);
                auto& quick=menu->AddPage("Quick actions");
                menu->Root().Submenu("Quick actions",quick).Hint("Common actions in one place");
                for (const auto id:{"player.heal","player.clearwanted","veh.repair","veh.clean","veh.flip","time.plus1"}) {
                    auto* feature=trainer.Find(id);
                    if (feature && trainer.Usable(*feature))
                        quick.Button(feature->label,[&trainer,feature]{trainer.Activate(*feature);});
                }
                if (quick.Items().empty()) quick.Button("Waiting for game services",[]{});
                auto& abilities=punch.Build(*menu);
                abilities.Toggle("Flight",&flight.enabled,[&]{flight.Toggle(trainer);})
                    .Hint("On foot   |   WASD / left stick   |   Space / A up   Ctrl / B down")
                    .Choice("Flight speed",&flight.limit,{"Cruise","Fast","Extreme"})
                    .Hint("Changes maximum flight speed.")
                    .Toggle("Double-tap A for Flight",&flightShortcut.enabled)
                    .Hint("Optional shortcut outside the menu. Off each session.");
                punch.Options(abilities);
                if (open) story.Tick(true);
                menu->RestorePath(path);
                menu->SetOpen(open);
                lastUsable = usable;
                lastExperimental = trainer.settings.allowExperimental;
            }
        }

        trainer.SetNoclipInput(static_cast<float>(forward.load() - backward.load()));
        // Skip position/speed queries while the status display is hidden.
        const bool status=trainer.settings.showStatus;
        trainer.settings.showStatus=status && menu->IsOpen();
        trainer.Tick();
        trainer.settings.showStatus=status;
        punch.Tick(trainer.Context(),menu->IsOpen());
        const int priorCharacter=story.current;
        story.Tick(menu->IsOpen());
        // A scene fade replaces the first row with a waiting message.
        // Re-settle the cursor on the first usable field once the page returns.
        if (menu->IsOpen() && priorCharacter!=story.current &&
            (&menu->Current()==story.wallet || &menu->Current()==story.profile))
            menu->RestorePath(menu->Path());
        auto ms=GetTickCount64();
        auto handle = [&](ui::Action action) {
            if (action == ui::Action::None) return;
            if (action != ui::Action::Select) trainer.DisarmGarage();
            const bool wasOpen = menu->IsOpen();
            if (wasOpen && (action==ui::Action::Left || action==ui::Action::Right || action==ui::Action::Select)) {
                const auto& rows=menu->Current().Items();
                const auto index=static_cast<std::size_t>(menu->Cursor());
                if (index<rows.size() && rows[index].dim) return;
            }
            if (!story.Handle(*menu,action)) menu->Handle(action);
            if (wasOpen!=menu->IsOpen()) story.refresh=0;
            capture.Update(menu->IsOpen());
            if (menu->IsOpen() != wasOpen) {
                api()->log(menu->IsOpen() ? "Yao Menu: menu open" : "Yao Menu: menu closed");
            }
        };
        auto padState=pad.Buttons(ms);
        const bool menuWasOpen=menu->IsOpen();
        handle(pad.Read(padState, menuWasOpen, ms));
        events.clear();
        {
            std::lock_guard lock(keyMutex);
            events.swap(pendingKeys);
        }
        for (auto key:events) {
            if (!story.Number(*menu,key)) handle(keys.Map(key));
        }
        const auto& flightContext=trainer.Context();
        const bool shortcutAvailable=flightShortcut.enabled && !menuWasOpen && !menu->IsOpen() && trainer::Valid(flightContext.ped) &&
            !flightContext.inVehicle && (!padState || !flightShortcut.Tracking(padState) ||
                (native_exists("IS_SCREEN_FADED_IN") && native_exists("IS_ENTITY_DEAD") && flight.Allowed(trainer)));
        if (flightShortcut.Read(padState,shortcutAvailable,ms)) {
            flight.enabled=!flight.enabled;
            flight.Toggle(trainer);
        }
        if (flight.enabled || flight.landing) {
            yao::Flight::Controls motion{};
            if (!menu->IsOpen()) {
                const int vertical=forward.load()-backward.load();
                const int horizontal=rightKey.load()-leftKey.load();
                auto buttons=padState?padState->buttons:0u;
                motion.forward=vertical || !padState ? float(vertical) : padState->forward;
                motion.side=horizontal || !padState ? float(horizontal) : padState->side;
                motion.lift=float((rise.load() || (buttons&XINPUT_GAMEPAD_A))-(descend.load() || (buttons&XINPUT_GAMEPAD_B)));
            }
            flight.Tick(trainer,motion,menu->IsOpen());
        }
        // Only capture a frame when the menu is actually visible after input.
        capture.Update(menu->IsOpen());
        if (menu->IsOpen()) {
            vi::DisableMenuControls();
            // Cover inputs already buffered on the opening frame. The SDK's
            // default list only disables frontend controls and a few actions.
            if (native_exists("DISABLE_CONTROL_ACTION")) {
                static const std::uint32_t actions[] = {
                    trainer::HashName32("INPUT_MOVE_LR"), trainer::HashName32("INPUT_MOVE_UD"),
                    trainer::HashName32("INPUT_LOOK_LR"), trainer::HashName32("INPUT_LOOK_UD"),
                    trainer::HashName32("INPUT_JUMP"), trainer::HashName32("INPUT_SPRINT"),
                    trainer::HashName32("INPUT_ENTER"), trainer::HashName32("INPUT_COVER")
                };
                for (auto action : actions) trainer::A::DISABLE_CONTROL_ACTION(0, action, false);
            }
            story.Tick(true);
            travel.Refresh();
            auto layout=trainer.WithFeedback(menu->Layout(style),style);
            if (trainer.settings.showStatus && !trainer.Status().empty()) {
                layout.push_back({ui::DrawCmd::Rect,0.025f,0.04f,0.35f,0.038f,style.header});
                layout.push_back({ui::DrawCmd::Text,0.035f,0.049f,0,0,style.text,trainer.Status(),style.hintScale,style.boldFont});
            }
            ui::Submit(backend,layout);
        }
        wait(0);
    }
}

}  // namespace

extern "C" SHVI_PLUGIN_EXPORT int shvi_plugin_load(const shvi_api* api) {
    if (!shvi_api_compatible(api)) return SHVI_E_ABI_MISMATCH;
    shvi::api() = api;
    const int result = api->keyboard_register(&OnKey, nullptr);
    if (result != SHVI_OK) return result;
    return api->script_register(SHVI_THIS_MODULE, ScriptMain, nullptr);
}
