// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include "trainer.hpp"
#include <array>

namespace yao {
class Punch {
    using Ref=trainer::Ref;
    using Time=std::uint32_t;
    using Vec=trainer::Vec3;
    struct Bounds { float left=-.98f,right=.98f,rear=-2.25f,nose=2.25f; };
    struct Contact {
        Ref ref{};
        bool vehicle=false,marked=false,sampled=false,pushed=false;
        float health=0;
        Bounds box{};
    };
    std::array<Contact,16> nearby{};
    unsigned count=0;
    Time scanned=0, lastHit=0, lastMove=0;
    bool taskHeld=false, hitOnce=false, moving=false;
    Ref lastTarget{};
    struct Injury {
        Ref ref{};
        Time since=0, pulses=0;
    };
    std::array<Injury,4> injuries{};
    Ref actor{};
    bool enabled=false, bleeding=true, bodyDamage=true, active=false, held=false;
    int power=1;
    Time started=0;
    // Both empty-hand identifiers occur in this core. Pc323 returned 5595784F.
    static constexpr unsigned hands=0x5595784f,unarmed=0xa2719263;
    // Model keys use the full 64 bits. Allow space for the core to return padded vector slots.
    static Bounds Dimensions(Ref r) {
        if (!shvi::native_exists("GET_MODEL_DIMENSIONS") || !shvi::native_exists("GET_ENTITY_MODEL")) return {};
        auto key=trainer::ModelOf(r);
        if (!key) return {};
        alignas(16) std::uint64_t lo[4]{},hi[4]{};
        shvi::invoke<void>(shvi::sdk::EngineHash("GET_MODEL_DIMENSIONS"),key,lo,hi);
        auto unpack=[](std::uint64_t n){return shvi::from_slots<float>(&n);};
        Bounds b{unpack(lo[0]),unpack(hi[0]),unpack(lo[1]),unpack(hi[1])};
        if (lo[0]>>32 || hi[0]>>32) {
            b.rear=unpack(lo[0]>>32);
            b.nose=unpack(hi[0]>>32);
        }
        if (!(b.left<-.12f && b.right>.12f && b.left>=-3 && b.right<=3 &&
              b.rear<-.4f && b.nose>.4f && b.rear>=-9 && b.nose<=9)) return {};
        return b;
    }
    static Vec Surface(Vec delta,Vec axis,Bounds b) {
        float length=std::hypot(axis.x,axis.y);
        if (!(length>.1f)) return delta;
        float x=axis.x/length,y=axis.y/length;
        float side=std::clamp(-delta.x*y+delta.y*x,b.left,b.right);
        float along=std::clamp(-delta.x*x-delta.y*y,b.rear,b.nose);
        return trainer::V(delta.x+side*y+along*x,delta.y-side*x+along*y,delta.z);
    }
    void Scan(Vec pos,Ref focus,Time now) {
        namespace A=trainer::A;
        std::array<Contact,16> next{};
        unsigned n=0;
        auto add=[&](Ref r,bool vehicle) {
            if (!trainer::Valid(r) || trainer::Same(actor,r) || !Exists(r)) return;
            for (unsigned i=0;i<n;++i) if (trainer::Same(r,next[i].ref)) return;
            if (vehicle?!A::IS_ENTITY_A_VEHICLE(r):(!A::IS_ENTITY_A_PED(r)||A::IS_PED_A_PLAYER(r))) return;
            if (trainer::Dist2(pos,A::GET_ENTITY_COORDS(r,true))>(vehicle?100.f:16.f)) return;
            for (unsigned i=0;i<count;++i) if (trainer::Same(nearby[i].ref,r) && nearby[i].vehicle==vehicle) {
                next[n++]=nearby[i];return;
            }
            auto& slot=next[n++];
            slot.ref=r;slot.vehicle=vehicle;
            if (vehicle) slot.box=Dimensions(r);
        };
        add(focus,false);
        Ref refs[256]{};
        for (auto kind:{SHVI_ENTITY_VEHICLE,SHVI_ENTITY_PED}) {
            int size=std::min(256,shvi::world_get_all(kind,refs,256));
            const unsigned cap=kind==SHVI_ENTITY_VEHICLE?8:16;
            for (int i=0;i<size && n<cap;++i) add(refs[i],kind==SHVI_ENTITY_VEHICLE);
        }
        if (!n && active) add(A::GET_CLOSEST_VEHICLE(pos,4.5f,0,70),true);
        nearby=next;count=n;scanned=now;
    }
    static bool Exists(Ref r) {
        return trainer::Valid(r) && trainer::A::DOES_ENTITY_EXIST(r);
    }
    static bool Ready() {
        for (auto name:{"GET_CURRENT_PED_WEAPON","DOES_ENTITY_EXIST","GET_ENTITY_COORDS","IS_ENTITY_A_PED",
             "IS_ENTITY_A_VEHICLE","IS_PED_A_PLAYER","GET_MELEE_TARGET_FOR_PED","IS_CONTROL_PRESSED",
             "GET_ENTITY_HEALTH","SET_ENTITY_HEALTH","GET_CLOSEST_VEHICLE","GET_VEHICLE_BODY_HEALTH",
             "HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY","GET_ENTITY_FORWARD_VECTOR","SET_ENTITY_VELOCITY","IS_SCREEN_FADED_IN"})
            if (!shvi::native_exists(name)) return false;
        return true;
    }
    static void End(Injury& i) {
        if (Exists(i.ref) && trainer::A::IS_ENTITY_A_PED(i.ref) && !trainer::A::IS_PED_A_PLAYER(i.ref)
            && shvi::native_exists("_FAKE_SET_PED_LOCO_INJURED"))
            trainer::A::_FAKE_SET_PED_LOCO_INJURED(i.ref,false,0.f);
        i={};
    }
    void Reset() {
        for (auto& i:injuries) End(i);
        actor={};active=held=taskHeld=hitOnce=moving=false;count=scanned=0;lastTarget={};
    }
    void UpdateInjuries(Time now) {
        namespace A=trainer::A;
        for (auto& i:injuries) {
            if (!trainer::Valid(i.ref)) continue;
            const auto age=now-i.since;
            if (age>=8000) {End(i);continue;}
            if (!bleeding || i.pulses>=4 || age<(i.pulses+1)*700) continue;
            if (!Exists(i.ref) || !A::IS_ENTITY_A_PED(i.ref) || A::IS_PED_A_PLAYER(i.ref)) {i={};continue;}
            const int health=A::GET_ENTITY_HEALTH(i.ref);
            if (health<=0) {End(i);continue;}
            A::SET_ENTITY_HEALTH(i.ref,std::max(0,health-10),actor,false,false);
            if (i.pulses++==0 && shvi::native_exists("_ADD_BLOOD_POOLS_FOR_PED"))
                A::_ADD_BLOOD_POOLS_FOR_PED(i.ref);
        }
    }
    void Hit(Ref target,bool vehicle,Time now,Vec forward) {
        namespace A=trainer::A;

        const float speed=power==0?12.f:power==1?22.f:34.f;
        if (vehicle) {
            if (bodyDamage) {
                if (shvi::native_exists("SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED")) A::SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED(target,true);
                if (shvi::native_exists("SET_VEHICLE_CAN_BREAK")) A::SET_VEHICLE_CAN_BREAK(target,true);
                if (shvi::native_exists("SET_VEHICLE_BODY_HEALTH"))
                    A::SET_VEHICLE_BODY_HEALTH(target,std::min(0.08f,A::GET_VEHICLE_BODY_HEALTH(target)));
                if (shvi::native_exists("SET_VEHICLE_DOOR_BROKEN"))
                    for (int panel=0;panel<6;++panel) A::SET_VEHICLE_DOOR_BROKEN(target,panel,false);
            }
        } else {
            int health=A::GET_ENTITY_HEALTH(target);
            if (health>0) A::SET_ENTITY_HEALTH(target,std::max(0,health-(60+power*20)),actor,false,false);
            if (shvi::native_exists("SET_PED_CAN_RAGDOLL")) A::SET_PED_CAN_RAGDOLL(target,true);
            if (bleeding && shvi::native_exists("APPLY_PED_BLOOD_DAMAGE_BY_ZONE"))
                A::APPLY_PED_BLOOD_DAMAGE_BY_ZONE(target,1.f,1.f,1.f,1.f);
            auto* slot=&injuries.front();
            for (auto& i:injuries) {
                if (trainer::Same(i.ref,target)) {slot=&i;break;}
                if (!trainer::Valid(i.ref) || now-i.since>now-slot->since) slot=&i;
            }
            End(*slot);
            *slot={target,now,0};
            if (shvi::native_exists("_FAKE_SET_PED_LOCO_INJURED")) A::_FAKE_SET_PED_LOCO_INJURED(target,true,1.f);
        }
        A::SET_ENTITY_VELOCITY(target,trainer::V(forward.x*speed,forward.y*speed,speed*0.35f));
        trainer::Trainer::Log(vehicle?"Yao Menu: Super punch vehicle hit":"Yao Menu: Super punch NPC hit");
    }
public:
    shvi::ui::Page& Build(shvi::ui::Menu& menu) {
        auto& p=menu.AddPage("Abilities");
        menu.Root().Submenu("Abilities",p).Hint("Flight and unarmed impact effects");
        p.Toggle("Super strength",&enabled,[this]{
            if (enabled && !Ready()) {
                enabled=false;
                trainer::Trainer::Log("Yao Menu: Super punch unavailable");
                return;
            }
            Reset();
            trainer::Trainer::Log(enabled?"Yao Menu: Super punch on":"Yao Menu: Super punch off");
        }).Hint("Unarmed strikes, shoves and body contact");
        return p;
    }
    void Options(shvi::ui::Page& p) {
        p
         .Choice("Force",&power,{"Strong","Super","Extreme"})
         .Toggle("Bleeding",&bleeding).Hint("Extra damage over four short ticks")
         .Toggle("Vehicle damage",&bodyDamage).Hint("Damage the body and break loose panels");
    }
    void Tick(const trainer::Ctx& c,bool open) {
        namespace A=trainer::A;
        if (!enabled) return;
        if (!trainer::Same(actor,c.ped)) {Reset();actor=c.ped;}
        if (!trainer::Valid(actor)) return;
        UpdateInjuries(c.nowMs);
        if (open || c.inVehicle || !A::IS_SCREEN_FADED_IN() ||
            (shvi::native_exists("IS_ENTITY_DEAD") && A::IS_ENTITY_DEAD(actor))) {
            active=held=taskHeld=moving=false;count=scanned=0;return;
        }
        static const auto attack=trainer::HashName32("INPUT_ATTACK"), melee=trainer::HashName32("INPUT_MELEE_ATTACK"),
            grapple=trainer::HashName32("INPUT_MELEE_GRAPPLE");
        const bool pressed=A::IS_CONTROL_PRESSED(0,attack) || A::IS_CONTROL_PRESSED(0,melee) || A::IS_CONTROL_PRESSED(0,grapple);
        const bool task=shvi::native_exists("IS_PED_RUNNING_MELEE_TASK") && A::IS_PED_RUNNING_MELEE_TASK(actor);
        const Time now=c.nowMs;
        const bool start=(pressed && !held) || (task && !taskHeld) || ((pressed || task) && now-started>=520);
        held=pressed;taskHeld=task;
        if (start) {started=now;active=true;}
        if (now-started>600) active=false;
        const float speed=shvi::native_exists("GET_ENTITY_SPEED")?A::GET_ENTITY_SPEED(actor):0;
        const bool walking=speed>.35f || (shvi::native_exists("GET_CONTROL_NORMAL") &&
            (std::abs(A::GET_CONTROL_NORMAL(0,trainer::HashName32("INPUT_MOVE_UD")))>.2f ||
             std::abs(A::GET_CONTROL_NORMAL(0,trainer::HashName32("INPUT_MOVE_LR")))>.2f));
        if (walking) {moving=true;lastMove=now;}
        else if (now-lastMove>220) moving=false;
        if (!active && !moving) {scanned=count=0;return;}
        unsigned current=0;
        A::GET_CURRENT_PED_WEAPON(actor,shvi_p2u(&current),0,false);
        // A held item must not turn ranged attacks into strength hits.
        // Body contact and explicit melee tasks remain eligible.
        if (current!=unarmed && current!=hands && !task) {
            active=false;
            if (!moving) return;
        }
        const auto pos=A::GET_ENTITY_COORDS(actor,true),front=A::GET_ENTITY_FORWARD_VECTOR(actor);
        auto focus=A::GET_MELEE_TARGET_FOR_PED(actor);
        if (start || !scanned || now-scanned>=(active?100u:200u)) Scan(pos,focus,now);
        Contact* best=nullptr;
        Vec direction=front;
        float rank=100.f;
        bool bestInContact=false;
        for (unsigned i=0;i<count;++i) {
            auto& candidate=nearby[i];
            const auto r=candidate.ref;
            const bool vehicle=candidate.vehicle;
            if (!Exists(r) || trainer::Same(r,actor) ||
                (vehicle?!A::IS_ENTITY_A_VEHICLE(r):(!A::IS_ENTITY_A_PED(r)||A::IS_PED_A_PLAYER(r)))) continue;
            const auto delta=trainer::Add(A::GET_ENTITY_COORDS(r,true),trainer::Mul(pos,-1.f));
            if (std::abs(delta.z)>(vehicle?2.3f:1.65f)) {candidate.pushed=false;continue;}
            const auto gap=vehicle?Surface(delta,A::GET_ENTITY_FORWARD_VECTOR(r),candidate.box):delta;
            const float dist=std::hypot(gap.x,gap.y);
            if (!(dist<2.8f)) {candidate.pushed=false;continue;}
            const float center=std::hypot(delta.x,delta.y);
            Vec normal=dist>.04f?trainer::Mul(gap,1.f/dist):
                center>.04f?trainer::Mul(delta,1.f/center):front;
            const float dot=normal.x*front.x+normal.y*front.y;
            bool touch=shvi::native_exists("IS_ENTITY_TOUCHING_ENTITY") && A::IS_ENTITY_TOUCHING_ENTITY(actor,r);
            const bool close=dot>.6f && dist<(vehicle?.46f:.7f);
            const bool contact=touch || close;
            if (!contact) candidate.pushed=false;
            // A stationary touch or a hit skipped on cooldown must not consume the shove.
            const bool push=moving && contact && !candidate.pushed;
            const bool marked=A::HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY(r,actor,false,false);
            const float hp=vehicle?A::GET_VEHICLE_BODY_HEALTH(r):float(A::GET_ENTITY_HEALTH(r));
            bool struck=active && marked && candidate.sampled && (!candidate.marked || hp<candidate.health);
            candidate.sampled=true;candidate.health=hp;candidate.marked=marked;
            const bool selected=trainer::Same(r,focus);
            const bool swing=active && now-started>=100 && now-started<=450 &&
                (touch || (dist<(vehicle?1.02f:1.55f) && (dot>.48f || selected)));
            if (!struck && !push && !swing) continue;
            if (hitOnce && now-lastHit<(trainer::Same(lastTarget,r)?290u:110u)) continue;
            if (!touch && !struck && shvi::native_exists("HAS_ENTITY_CLEAR_LOS_TO_ENTITY") &&
                !A::HAS_ENTITY_CLEAR_LOS_TO_ENTITY(actor,r,false,false)) continue;
            const float score=dist-(struck?6.f:0.f)-(selected?2.f:0.f)-(touch?1.f:0.f);
            if (score<rank) {rank=score;best=&candidate;bestInContact=contact;direction=normal;}
        }
        if (best) {
            if (bestInContact) best->pushed=true;
            active=false;hitOnce=true;lastHit=now;lastTarget=best->ref;
            Hit(best->ref,best->vehicle,now,direction);
        }
    }
};
}
