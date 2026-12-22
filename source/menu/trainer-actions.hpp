// SPDX-License-Identifier: GPL-3.0-or-later
// Story vehicle registration and inventory flow adapted from VIctoryTrainer
// (Keel62155, 5e5115a3faba5ba71e4f95655439b69ec0fde1e2), samples/trainer/trainer.hpp.
// This adapter uses the shipped Story Mode core and keeps the SDK checkout unchanged.
#pragma once
#include <charconv>
#include "trainer.hpp"
#include "garage.hpp"

namespace yao {
class Trainer final : public trainer::Trainer {
    using Ref = trainer::Ref;
    using u32 = std::uint32_t;
    using u64 = std::uint64_t;
    using Page = shvi::ui::Page;

    std::string notice_;
    u32 noticeAt_ = 0;
    void Notify(const std::string& message) {
        notice_ = message;
        noticeAt_ = Context().nowMs;
        Log("Yao Menu: " + message);
    }

    static constexpr u32 kJason = 0x072B3FF4u, kLucia = 0xD058819Fu;
    static u32 PlayingAs() {
        return trainer::A::VI_GET_PLAYER_CHARACTER_HASH(trainer::A::GET_PLAYER_INDEX());
    }
    static u64 VehicleService(u32 who) {
        return shvi::invoke<u64>(shvi::sdk::EngineHash("VI_GET_STORY_VEHICLE_SERVICE"), who);
    }
    static u32 ItemSerial(u64 detail, u32 who) {
        return shvi::invoke<u32>(shvi::sdk::EngineHash("VI_GET_STORY_VEHICLE_ITEM_SERIAL"), detail, who);
    }
    Garage garage_;
    bool collecting_=false,garageDirty_=false;
    void Collect() {
        if (garageDirty_ || garage_.Pending()) return Notify("Finish with Save and Restart first.");
        if (!garage_.current || PlayingAs()!=kJason) return Notify("No compatible Jason garage snapshot.");
        if (Context().inVehicle && u32(trainer::A::DECOR_GET_INT(Context().veh,0x45EEBD7D))==garage_.current)
            return Notify("Already active. Save to keep your latest changes.");
        BeginRegistration(false,true);
    }
    bool checkingSwap_=false,waitingSave_=false;
    u32 checkStart_=0;
    void SaveAndRestart() {
        if (!garage_.Pending() || garage_.Waiting()) return Notify("Choose a garage change first.");
        if (!trainer::Valid(Context().ped) || !shvi::native_exists("IS_SCREEN_FADED_IN") ||
            !trainer::A::IS_SCREEN_FADED_IN() || PlayingAs()!=kJason)
            return Notify("Return to free roam as Jason first.");
        bool accepted=shvi::native_exists("_QUEUE_SAVEGAME_OPERATION") && trainer::A::_QUEUE_SAVEGAME_OPERATION(0);
        Log(accepted ? "Yao Menu: save request accepted" : "Yao Menu: save unavailable, awaiting autosave");
        auto message=garage_.Restart();
        waitingSave_=garage_.Waiting();
        Notify(waitingSave_ && accepted ? "Save requested. Verifying before restart..." : message);
    }
    void QueueSwap() {
        if (checkingSwap_) return;
        checkStart_=Context().nowMs;
        CheckSwap();
    }
    void CheckSwap() {
        checkingSwap_=false;
        if (Context().nowMs-checkStart_>4000) return Notify("Garage service timed out.");
        if (PlayingAs()!=kJason || Context().inVehicle || !trainer::Valid(Context().ped))
            return Notify("Stand on foot as Jason first.");
        if (garageDirty_ || trainer::Valid(registrationVehicle_)) return Notify("Finish with Save and Restart first.");
        if (!shvi::api() || !SHVI_API_HAS(shvi::api(),script_function_call) || !shvi::api()->script_function_call)
            return Notify("Story service unavailable.");
        auto manager=VehicleService(kJason);
        if (manager==1) {checkingSwap_=true;return;}
        if (!manager) return Notify("Garage service unavailable.");
        u64 guid[2]{},tracked=0;
        u32 equipped=0;
        const u64 args[]{manager,kJason};
        if (!EquippedVehicleSerial(manager,kJason,guid,equipped) ||
            shvi::script_function_call(0x0E8E47D1u,0x2373F9,args,2,&tracked,1)!=SHVI_OK ||
            u32(tracked)!=equipped) return Notify("Story tracking is not ready.");
        Notify(garage_.Request(equipped,Context().nowMs));
    }
    Ref registrationVehicle_{}, selectedCar_{}, selectedPed_{};
    u32 selectedAt_=0, selectedModel_=0, selectedCharacter_=0, selectedSerial_=0;
    bool BesideCar(Ref car) const {
        namespace A=trainer::A;
        auto& c=Context();
        if (c.inVehicle || !trainer::Same(c.ped,selectedPed_) || !A::DOES_ENTITY_EXIST(car) ||
            !A::IS_PED_ON_FOOT(c.ped) || A::IS_PED_GETTING_INTO_A_VEHICLE(c.ped) ||
            A::GET_ENTITY_MODEL(car)!=selectedModel_) return false;
        auto p=A::GET_ENTITY_COORDS(c.ped,true), v=A::GET_ENTITY_COORDS(car,true);
        return std::hypot(p.x-v.x,p.y-v.y,p.z-v.z)<=10.f;
    }
    u32 registrationStart_ = 0, registrationChecked_ = 0, registrationSerial_ = 0;
    u32 registrationGrant_ = 0, registrationPrevious_ = 0, registrationCharacter_ = 0;
    bool registrationSent_ = false, registrationFinalized_ = false, registrationCheckOnly_ = false;
    void FinishRegistration(const std::string& message) {
        registrationVehicle_ = {};
        Notify(message);
    }
    bool restoreOwnership_=false;
    std::string RestoreOwnership(u32 equipped,u32 tracked) {
        using namespace trainer::A;
        auto car=registrationVehicle_;
        if (!equipped || equipped==UINT32_MAX || equipped!=tracked || equipped!=registrationSerial_ ||
            PlayingAs()!=registrationCharacter_ || !DOES_ENTITY_EXIST(car) ||
            u32(DECOR_GET_INT(car,0x45EEBD7D))!=equipped)
            return "Enter your active personal car and try again.";
        if (!shvi::native_exists("IS_VEHICLE_STOLEN") || !shvi::native_exists("SET_VEHICLE_IS_STOLEN"))
            return "Vehicle ownership service unavailable.";
        if (!IS_VEHICLE_STOLEN(car)) return "Personal car confirmed. Stolen flag already clear.";
        SET_VEHICLE_IS_STOLEN(car,false);
        bool stolen=IS_VEHICLE_STOLEN(car);
        Log(stolen ? "Yao Menu: stolen flag remains" : "Yao Menu: stolen flag cleared");
        return stolen ? "Still flagged stolen. Try again after recall." : "Stolen flag cleared. Save before restarting.";
    }
    void BeginRegistration(bool checkOnly,bool collecting=false,bool restore=false) {
        const auto& c = Context();
        if (trainer::Valid(registrationVehicle_)) return Notify("Vehicle request already in progress");
        if (!c.inVehicle && (checkOnly || !trainer::Valid(selectedCar_))) return Notify("Enter a vehicle first");
        if (!shvi::api() || !SHVI_API_HAS(shvi::api(), script_function_call) || !shvi::api()->script_function_call)
            return Notify("Story scripts unavailable");
        for (auto name : {"VI_GET_PLAYER_CHARACTER_HASH", "GET_PLAYER_INDEX", "DOES_ENTITY_EXIST", "DECOR_GET_INT",
                          "VI_GET_STORY_VEHICLE_SERVICE", "VI_GET_STORY_VEHICLE_ITEM_SERIAL"})
            if (!shvi::native_exists(name)) return Notify(std::string("Missing service: ") + name);
        const u32 who = PlayingAs();
        if (who != kJason && who != kLucia) return Notify("Switch to a story character first");
        if (!checkOnly) {
            if (garage_.current && !collecting) return Notify("Use Car Garage to protect the active car.");
            for (auto name : {"GET_ENTITY_MODEL","GET_ENTITY_COORDS","IS_PED_ON_FOOT","IS_PED_GETTING_INTO_A_VEHICLE"})
                if (!shvi::native_exists(name)) return Notify(std::string("Missing service: ") + name);
            if (c.inVehicle) {
                if (!trainer::A::DOES_ENTITY_EXIST(c.veh)) return Notify("Vehicle unavailable");
                selectedCar_=c.veh;
                selectedPed_=c.ped;
                selectedCharacter_=who;
                selectedAt_=c.nowMs;
                selectedModel_=trainer::A::GET_ENTITY_MODEL(c.veh);
                selectedSerial_=trainer::A::DECOR_GET_INT(c.veh,0x45EEBD7D);
                return Notify("Exit, stand beside it and select again within 60s.");
            }
            if (who!=selectedCharacter_ || c.nowMs-selectedAt_>=60000 || !BesideCar(selectedCar_) ||
                u32(trainer::A::DECOR_GET_INT(selectedCar_,0x45EEBD7D))!=selectedSerial_) {
                selectedCar_={};
                return Notify("Selection expired or changed. Reselect from inside.");
            }
        }
        registrationVehicle_ = checkOnly ? c.veh : selectedCar_;
        if (!checkOnly) selectedCar_={};
        registrationStart_ = c.nowMs;
        registrationSerial_ = 0;
        registrationSent_ = registrationFinalized_ = false;
        registrationCharacter_ = who;
        collecting_=collecting;
        registrationCheckOnly_ = checkOnly;
        restoreOwnership_=restore;
        Notify(checkOnly ? "Checking personal vehicle..." : "Registering personal vehicle...");
        StepRegistration();
    }

    std::uint32_t GarageItemSerial(std::uint64_t inventory, const std::uint64_t* guid, std::uint32_t who) {
        if (!guid[0] && !guid[1]) return 0;
        std::uint64_t item = 0, valid = 0, detail = 0;
        const std::uint64_t lookup[]{inventory, guid[0], guid[1], reinterpret_cast<std::uint64_t>(&item)};
        if (shvi::script_function_call(0x08D17348u, 0x6F19F, lookup, 4, &valid, 1) != SHVI_OK ||
            !static_cast<std::uint32_t>(valid) || !item) return 0;
        if (shvi::script_function_call(0x08D17348u, 0x2756B9, &item, 1, &detail, 1) != SHVI_OK || !detail) return 0;
        return ItemSerial(detail, who);
    }

    bool EquippedVehicleSerial(std::uint64_t manager, std::uint32_t who, std::uint64_t (&guid)[2], std::uint32_t& serial) {
        alignas(16) std::uint64_t inventory = 0, ready = 0;
        const std::uint64_t lookup[]{manager, who, reinterpret_cast<std::uint64_t>(&inventory), 0};
        if (shvi::script_function_call(0x0E8E47D1u, 0x4C5B7, lookup, 4, &ready, 1) != SHVI_OK ||
            !static_cast<std::uint32_t>(ready) || !inventory) return false;
        if (shvi::script_function_call(0x08D17348u, 0x6E0BD, &inventory, 1, guid, 2) != SHVI_OK) return false;
        serial = GarageItemSerial(inventory, guid, who);
        if (serial) return true;
        // After loading a save the cached GUID can still reference a demoted car.
        // Walk the same owned-item list the game uses when updating vehicle equipment.
        std::uint64_t list = 0, count = 0;
        const std::uint64_t owned[]{inventory, reinterpret_cast<std::uint64_t>(&list)};
        if (shvi::script_function_call(0x08D17348u, 0x612CD5, owned, 2, &ready, 1) != SHVI_OK || !list ||
            shvi::script_function_call(0xB6CB0CEBu, 0x81050, &list, 1, &count, 1) != SHVI_OK) return false;
        if (count > 256) return false;  // Reject invalid or excessive garage scans on the game thread.
        for (std::uint32_t i = 0; i < count; ++i) {
            std::uint64_t row[8]{};
            const std::uint64_t index[]{list, i};
            if (shvi::script_function_call(0xB6CB0CEBu, 0x810A2, index, 2, row, 8) != SHVI_OK) return false;
            serial = GarageItemSerial(inventory, row, who);
            if (serial) {
                guid[0] = row[0];
                guid[1] = row[1];
                return true;
            }
        }
        return !(guid[0] || guid[1]);  // An unreadable cached car is not an empty garage.
    }

    void StepRegistration() {
        const std::uint32_t who = registrationCharacter_;
        const std::string name = who == kJason ? "Jason" : "Lucia";
        // The shop can store the physical car. Never invoke either write while seated.
        if (PlayingAs()!=who || (registrationCheckOnly_
            ? !trainer::Same(Context().veh,registrationVehicle_) || !trainer::A::DOES_ENTITY_EXIST(registrationVehicle_)
            : !registrationSent_ && !BesideCar(registrationVehicle_))) {
            FinishRegistration(registrationSent_ ? "Character changed. Garage update unverified."
                                                 : "Vehicle or character changed. Reselect the car.");
            return;
        }
        if (Context().nowMs - registrationStart_ >= 10000) {
            FinishRegistration(registrationSent_ ? "Game did not confirm the personal vehicle swap."
                                                 : "Story vehicle service is unavailable.");
            return;
        }
        if (registrationSent_ && Context().nowMs - registrationChecked_ < 200) return;
        const auto manager = VehicleService(who);
        if (manager == 1) return;  // Wait for the main story VM.
        if (!manager) {
            if (!registrationSent_) FinishRegistration("Story vehicle service is unavailable.");
            return;
        }
        registrationChecked_ = Context().nowMs;
        // A car without a serial receives one during the game's registration.
        if ((!registrationSerial_ || registrationSerial_ == UINT32_MAX) && trainer::A::DOES_ENTITY_EXIST(registrationVehicle_))
            registrationSerial_ = static_cast<std::uint32_t>(trainer::A::DECOR_GET_INT(registrationVehicle_, 0x45EEBD7D));
        std::uint32_t equipped = 0;
        alignas(16) std::uint64_t guid[2]{};
        if (!EquippedVehicleSerial(manager, who, guid, equipped)) {
            if (!registrationSent_) FinishRegistration("Could not read " + name + "'s equipped vehicle.");
            return;
        }
        const std::uint64_t lookup[]{manager, who};
        std::uint64_t result = 0;
        if (shvi::script_function_call(0x0E8E47D1u, 0x2373F9, lookup, 2, &result, 1) != SHVI_OK) {
            if (!registrationSent_) FinishRegistration("Could not read " + name + "'s personal vehicle.");
            return;
        }
        const auto tracked = static_cast<std::uint32_t>(result);
        if (!registrationSent_ || registrationSerial_==equipped) {
            Log("Yao Menu: vehicle serial "+std::to_string(registrationSerial_)+
                " garage "+std::to_string(equipped)+" tracked "+std::to_string(tracked));
        }
        if (!registrationSent_ && collecting_ && (tracked!=garage_.current || tracked!=equipped ||
            garage_.Pending() || garageDirty_ || who!=kJason))
            return FinishRegistration("Finish with Save and Restart first.");
        if (!registrationSent_) registrationPrevious_ = tracked;
        if (registrationCheckOnly_ && restoreOwnership_) {
            if (who!=kJason || !garage_.current || garage_.current!=equipped || equipped!=tracked ||
                registrationSerial_!=equipped || garageDirty_ || garage_.Pending())
                return FinishRegistration("Enter Jason's active personal car first.");
            auto status=RestoreOwnership(equipped,tracked);
            Log("Yao Menu: "+status);
            if (!garage_.Queue(equipped,"untrack"))
                return FinishRegistration("Tracker check could not be queued.");
            return FinishRegistration("Tracker check queued. Choose Save and Restart.");
        }
        if (registrationCheckOnly_) {  // read only: never reaches the grant below
            const bool mine = registrationSerial_ && registrationSerial_ != UINT32_MAX && registrationSerial_ == equipped;
            char b[200];
            if (mine && tracked == equipped)
                std::snprintf(b, sizeof(b), "This is %s's personal vehicle (serial %u).", name.c_str(), equipped);
            else if (mine)
                std::snprintf(b, sizeof(b), "This car is in %s's garage, but the story still tracks serial %u.", name.c_str(), tracked);
            else if (equipped)
                std::snprintf(b, sizeof(b), "%s's personal vehicle is another car (serial %u).", name.c_str(), equipped);
            else
                std::snprintf(b, sizeof(b), "%s has no personal vehicle registered.", name.c_str());
            FinishRegistration(b);
            return;
        }
        if (registrationSerial_ && registrationSerial_ != UINT32_MAX && registrationSerial_ == equipped) {
            if (tracked == equipped) {
                if (registrationSent_ && trainer::A::DOES_ENTITY_EXIST(registrationVehicle_))
                    Log("Yao Menu: "+RestoreOwnership(equipped,tracked));
                if (collecting_ && registrationSent_)
                    return FinishRegistration(garage_.RecordAddition(equipped)
                        ? "Choose Save and Restart to finish adding."
                        : "Registered only. Save and restart to refresh.");
                FinishRegistration(registrationSent_ ? name + "'s garage updated. Car may be stored."
                                                     : "This is already " + name + "'s personal vehicle.");
                return;
            }
            if (registrationFinalized_ || (registrationSent_ && Context().nowMs - registrationGrant_ < 1000)) return;
            // The garage grant may finish before its story tracking callback.
            // Resume that callback with the actual equipped GUID, once, while
            // the same vehicle and original personal slot can still be verified.
            if (tracked && tracked != UINT32_MAX && tracked != registrationPrevious_) {
                FinishRegistration(name + "'s personal vehicle changed during registration.");
                return;
            }
            // The tracking callback can store the car. After submission,
            // verify the saved serials without requiring a world entity.
            if (PlayingAs() != who || !BesideCar(registrationVehicle_) ||
                static_cast<std::uint32_t>(trainer::A::DECOR_GET_INT(registrationVehicle_, 0x45EEBD7D)) != equipped) return;
            const auto previous = tracked == UINT32_MAX ? 0u : tracked;
            const std::uint64_t finish[]{manager, registrationVehicle_.lo, registrationVehicle_.hi, 1,
                                         equipped, guid[0], guid[1], previous, previous ? 1u : 0u};
            registrationFinalized_ = registrationSent_ = true;
            Log("Yao Menu: completing personal vehicle tracking");
            if (shvi::script_function_call(0x0E8E47D1u, 0x3A1A82, finish, 9, nullptr, 0) != SHVI_OK)
                FinishRegistration("Game could not finish tracking the equipped vehicle.");
            return;
        }
        if (registrationSent_) return;
        if (collecting_) garageDirty_=true;
        registrationSent_ = true;
        registrationGrant_ = Context().nowMs;
        // Register through the same service as the shop, using the story grant cost.
        const std::uint64_t args[]{manager, registrationVehicle_.lo, registrationVehicle_.hi,
                                  0, 0, 0, 1, 0, 1, 1, 0, 0, 0, 0x8DDD3E99};
        if (shvi::script_function_call(0x0E8E47D1u, 0x3B079C, args, 14, nullptr, 0) != SHVI_OK)
            FinishRegistration("Game refused the personal vehicle swap.");
    }

    // Only offer portable items from the named VIctoryTrainer catalog. Do not
    // queue the upstream async item helper or run its multi-minute loadout scan.
    struct Item { u32 id; const char* label; };
    static constexpr Item items_[] = {
        {0x5875B5DCu,"Klose K17"}, {0x9C7767FEu,"Arras Bullhead"}, {0x9B877501u,"Vom Feuer VF5"},
        {0x298D4E30u,"Duke 556"}, {0xF238661Cu,"Fortune & Son Moreland 850"}, {0x13A8DC79u,"Fortune & Son Laird 350"},
        {0x241C85A2u,"Wortham W-10"}, {0x5DD5E66Du,"Kozlov KZ-59"}, {0xA0F6D6A7u,"Scorpio Nipper .38"},
        {0x362C337Eu,"Girardi ES9"}, {0x6EE185ACu,"Mason & Keen Longshot"}, {0xF6F083A9u,"Fairview FF-50"},
        {0x2F824957u,"Fairview FF-SR"}, {0x817F229Bu,"Zhang Wu Type 9"}, {0x42A2194Au,"Schlamm DW-9"},
        {0xEBA4BBDEu,"Flashlight"}, {0xD39BACD9u,"Crowbar"}, {0x29E48687u,"Baseball Bat"},
    };
    int selection_ = 0;
    enum class Stage { Idle, Grant, Draw, Confirm } stage_ = Stage::Idle;
    u32 phaseStart_ = 0;
    Ref recipient_{};
    Item requested_{};
    void EndGrant(const std::string& result) {
        stage_ = Stage::Idle;
        Notify(std::string(requested_.label) + " / " + result);
    }
    void BeginGrant() {
        if (stage_ != Stage::Idle) return Notify("Inventory request already in progress");
        if (!trainer::Valid(Context().ped)) return Notify("Wait for your story character");
        if (!shvi::native_exists("VI_GIVE_WEAPON") || !shvi::native_exists("VI_DRAW_WEAPON"))
            return Notify("Inventory service unavailable");
        recipient_ = Context().ped;
        requested_ = items_[selection_];
        phaseStart_ = Context().nowMs;
        stage_ = Stage::Grant;
        Notify(std::string("Requesting ") + requested_.label);
        StepGrant();
    }
    void StepGrant() {
        if (!trainer::Same(recipient_, Context().ped)) return EndGrant("character changed");
        const u32 elapsed = Context().nowMs - phaseStart_;
        const bool fallback = elapsed >= 750;
        const u32 hash = requested_.id;
        if (stage_ == Stage::Grant) {
            if (elapsed > 3000) return EndGrant("inventory timed out");
            const int result = shvi::invoke<int>(shvi::sdk::EngineHash("VI_GIVE_WEAPON"), hash, 250, fallback);
            if (result == 3) return; // Host requested the inventory tick. No request submitted.
            if (result == -3) return EndGrant("no free slot");
            if (result == -2) return EndGrant("inventory not ready");
            if (result != 1 && result != 2) return EndGrant("inventory refused request");
            stage_ = Stage::Draw;
            phaseStart_ = Context().nowMs;
            Log(result == 1 ? "Yao Menu: grant submitted" : "Yao Menu: already carried");
            if (result == 1) return; // Inventory commits on a subsequent tick.
        }
        if (stage_ == Stage::Draw) {
            if (elapsed > 6000) return EndGrant("item not confirmed");
            const int result = shvi::invoke<int>(shvi::sdk::EngineHash("VI_DRAW_WEAPON"), hash, fallback);
            if (result == 0 || result == 3) return;
            if (result != 1 && result != 2) return EndGrant("could not equip");
            stage_ = Stage::Confirm;
            phaseStart_ = Context().nowMs;
            return;
        }
        u32 held = 0;
        if (shvi::native_exists("GET_CURRENT_PED_WEAPON"))
            trainer::A::GET_CURRENT_PED_WEAPON(recipient_, shvi_p2u(&held), 0, false);
        if (held == hash) {
            if (shvi::native_exists("_REFILL_AMMO_IN_CURRENT_PED_WEAPON"))
                trainer::A::_REFILL_AMMO_IN_CURRENT_PED_WEAPON(recipient_);
            EndGrant("equipped");
        } else if (elapsed > 2500) EndGrant("in inventory, equip unconfirmed");
    }

public:
    bool SelectionLive() const {
        return trainer::Valid(selectedCar_) && Context().nowMs-selectedAt_<60000;
    }
    int GarageState() const {
        if (!garage_.current) return 0;
        return int(SelectionLive()) | (garage_.Pending()<<1) | (waitingSave_<<2) | (garageDirty_<<3) |
            (garage_.Armed(Context().nowMs)<<4) | (trainer::Valid(registrationVehicle_)<<5);
    }
    bool LoadGarage(const std::string& dir) { return garage_.Load(dir); }
    void GarageFeedback() {
        if (waitingSave_ && !garage_.Waiting()) {
            waitingSave_=false;
            Notify("Save not confirmed. Restart cancelled.");
        }
    }
    void DisarmGarage() { checkingSwap_=false;garage_.Disarm(); }
    void InitialPopulation(const char* traffic, const char* npcs, const char* legacyHalf) {
        auto parse = [](const char* raw) -> int {
            if (!raw) return -1;
            const std::string_view text(raw);
            int percent{};
            const auto last = text.data() + text.size();
            auto [end, error] = std::from_chars(text.data(), last, percent);
            return error == std::errc{} && end == last && percent >= 0 && percent <= 100
                ? percent : -1;
        };
        auto apply = [this](int percent, const char* value, const char* toggle) -> trainer::Feature* {
            if (percent < 0 || percent == 100) return nullptr;
            auto* density = Find(value);
            auto* hold = Find(toggle);
            if (!density || !hold || hold->blocked) return nullptr;
            density->f = static_cast<float>(percent) / 100.f;
            hold->on = true;
            return hold;
        };
        int vehicles = parse(traffic);
        if (!traffic && legacyHalf && std::string_view(legacyHalf) == "1") vehicles = 50;
        apply(vehicles, "world.traffic", "world.holdtraffic");
        launchPedDensity_ = apply(parse(npcs), "world.peds", "world.holdpeds");
    }
    Trainer() {
        auto& features = Features();
        // Remove the replaced actions and controls known to do nothing or
        // crash in upstream tests. Never unlock a blocked action by forcing it.
        std::erase_if(features, [](const trainer::Feature& f) {
            return f.id == "player.model" || f.id == "weapon.give" || f.id == "weapon.giveall" || f.id == "weapon.givecount" ||
                   f.id == "weapon.equip" || f.id == "weapon.bestcollection" ||
                   f.id == "weather.rain" || f.id == "weather.wind" || f.id == "world.deletevehicles" ||
                   f.id == "spawn.deletevehicles" || f.id == "world.deletepeds" || f.id == "spawn.deletepeds";
        });
        Find("veh.own")->label = "Clear stolen flag only";
        for (auto& f : features) {
            if (f.cat != trainer::Category::Vehicle || !f.run || f.kind != trainer::Kind::Action ||
                f.id == "veh.warpnearest") continue;
            f.run = [this, run = std::move(f.run)](trainer::Ctx& c, trainer::Feature& action) {
                if (!c.inVehicle) {
                    return Notify("Enter a vehicle first");
                }
                run(c, action);
            };
        }
    }
    void BuildMenu(shvi::ui::Menu& menu) {
        trainer::Trainer::BuildMenu(menu);
        for (const auto& row : menu.Root().Items()) {
            if (!row.page || (row.label != "Weapons" && row.label != "Vehicle")) continue;
            Page& page = *row.page;
            Page& more = menu.AddPage(row.label);
            more = std::move(page);
            page = Page(row.label);
            if (row.label == "Vehicle") {
                if (garage_.current) {
                    auto& cars=menu.AddPage("Car Garage");
                    page.Submenu("Car Garage",cars).Hint("Collect, recall or fix a personal car as Jason")
                        .Tag(std::to_string(garage_.names.size()+1)+" total",{35,100,90,235});
                    const bool pending=garage_.Pending(), empty=garage_.names.empty();
                    const bool busy=garageDirty_ || pending || trainer::Valid(registrationVehicle_);
                    const bool selected=SelectionLive();
                    cars.Section("Active at launch   /   "+garage_.active)
                        .Section(waitingSave_ ? "Verifying game save" : pending ? "Next   /   Save and Restart" :
                            garageDirty_ ? "Save and restart to refresh" : selected ? "Exit and stand beside your car" : "Add a car")
                        .Button(selected ? "Confirm this car on foot" : "Add current car",[this]{Collect();})
                        .Hint(selected ? "Stay within 10 m. Confirm within 60 seconds of selection." :
                            "Select while seated. Then get out and confirm beside the car.").Dim(busy)
                        .Button("Remove tracker and fix stolen status",[this]{BeginRegistration(true,false,true);})
                        .Hint("Sit in the active car. Save and Restart removes its tracker.").Dim(busy)
                        .Section("Stored cars   /   "+std::to_string(garage_.names.size()))
                        .Choice("Browse",&garage_.choice,empty ?
                            std::vector<std::string>{"Empty"}:garage_.names,[this]{garage_.Disarm();})
                        .Hint(empty ? "Add a car first." : "Left or right to browse by model, plate and serial.").Dim(empty || busy)
                        .Button(garage_.Armed(Context().nowMs) ? "Confirm swap" : "Make selected car active",[this]{QueueSwap();})
                        .Hint("On foot, select twice. Recall removes the selected car's tracker.").Dim(empty || busy)
                        .Section("Finish   /   Keep autosave enabled")
                        .Button("Save and Restart",[this]{SaveAndRestart();})
                        .Hint("Requests a game save, verifies it and restarts automatically.").Dim(!pending || waitingSave_)
                        .Button("Cancel pending change",[this]{waitingSave_=false;Notify(garage_.Cancel());})
                        .Hint("Keeps the current car active. Does not undo registration.").Dim(!pending);
                }
                page.Section("Story garage")
                    .Button("Check personal vehicle", [this]{ BeginRegistration(true); })
                    .Hint("Check the current character's garage and tracking");
                if (!garage_.current)
                    page.Button("Make this my personal vehicle", [this]{ BeginRegistration(false); })
                        .Hint("Select inside, repeat on foot nearby. May store car and autosave.");
                page.Button("Enter nearest vehicle", [this]{
                        if (!Activate("veh.warpnearest")) Notify("Vehicle entry unavailable");
                    })
                    .Hint("Looks for a vehicle within 80 metres")
                    .Submenu("Repair, handling and more", more);
            } else {
                std::vector<std::string> options;
                for (const auto& item : items_) options.emplace_back(item.label);
                page.Section("Inventory")
                    .Choice("Weapon", &selection_, std::move(options))
                    .Button("Give and equip", [this]{ BeginGrant(); })
                    .Hint("Equips a carried item without adding a duplicate")
                    .Submenu("Ammo and more", more);
            }
        }
    }
private:
    trainer::Feature* launchPedDensity_ = nullptr;
    trainer::Feature* trafficValue_ = nullptr;
    trainer::Feature* trafficHold_ = nullptr;
    trainer::Feature* pedestrianValue_ = nullptr;
    trainer::Feature* pedestrianHold_ = nullptr;
    float populationScale_ = 1.f;

    struct ScopedDensity {
        trainer::Feature* value;
        trainer::Feature* hold;
        float previous = 1.f;
        bool enabled = false;
        ScopedDensity(trainer::Feature* value, trainer::Feature* hold, float scale)
            : value(value), hold(value && hold && scale < 1.f && !hold->blocked ? hold : nullptr) {
            if (!this->hold) return;
            previous = value->f;
            enabled = hold->on;
            // Use the selected manual multiplier as the ceiling. With the
            // manual override off the ambient baseline is the title default.
            value->f = (enabled ? previous : 1.f) * scale;
            hold->on = true;
        }
        ~ScopedDensity() {
            if (!hold) return;
            value->f = previous;
            hold->on = enabled;
        }
    };
public:
    void SqueezerPopulation(int percent) {
        if (!trafficHold_) {
            trafficValue_ = Find("world.traffic");
            trafficHold_ = Find("world.holdtraffic");
            pedestrianValue_ = Find("world.peds");
            pedestrianHold_ = Find("world.holdpeds");
        }
        populationScale_ = static_cast<float>(std::clamp(percent, 50, 100)) / 100.f;
    }
    void Tick() {
        ScopedDensity vehicles(trafficValue_, trafficHold_, populationScale_);
        ScopedDensity pedestrians(pedestrianValue_, pedestrianHold_, populationScale_);
        trainer::Trainer::Tick();
        // Selecting NPC density in the launcher opts in to this one experimental
        // multiplier. Keep the host's native/profile availability check and
        // let the regular tick own it when experimental menu actions are enabled.
        if (auto* ped = pedestrians.hold ? pedestrians.hold : launchPedDensity_;
            ped && ped->on && ped->available && !ped->blocked &&
            ped->weakest <= trainer::Conf::Guide && !Usable(*ped) &&
            trainer::Valid(Context().ped) && ped->run) {
            auto context = Context();
            ped->run(context, *ped);
        }
        if (checkingSwap_) CheckSwap();
        if (trainer::Valid(registrationVehicle_)) StepRegistration();
        if (stage_ != Stage::Idle) StepGrant();
    }
    shvi::ui::DrawList WithFeedback(shvi::ui::DrawList list, const shvi::ui::Style& s) const {
        using namespace shvi::ui;
        if (!notice_.empty() && Context().nowMs - noticeAt_ < 5000) {
            list.push_back({DrawCmd::Rect, s.x, s.y - 0.04f, s.width, 0.036f, s.header});
            list.push_back({DrawCmd::Text, s.x + s.padX, s.y - 0.03f, 0, 0, s.text,
                FitText(notice_, s.width - 2*s.padX, s.hintScale, s.boldFont, s), s.hintScale, s.boldFont});
        }
        return list;
    }
};
} // namespace yao

