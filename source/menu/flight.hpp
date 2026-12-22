// SPDX-License-Identifier: GPL-3.0-or-later
// Gravity handling adapted from VIctoryTrainer 5e5115a, samples/trainer/trainer.hpp.
#pragma once
#include "trainer.hpp"
#include <optional>
namespace yao {
struct Flight {
    using Vec=trainer::Vec3;
    using Ref=trainer::Ref;
    struct Controls { float forward=0,side=0,lift=0; };
    bool enabled=false;
    Ref pilot{};
    float speed=0,yaw=0,climb=0;
    bool landing=false,starting=false;
    std::uint32_t landingStart=0;
    int limit=1;
    std::optional<float> altitude;
    static float Approach(float value,float target,float step) {
        return value+std::clamp(target-value,-step,step);
    }
    Vec Motion(float dt,Controls input,float cameraYaw,float z,float height) {
        dt=std::clamp(dt,0.f,0.1f);
        constexpr float limits[]={18,40,70};
        const float throttle=std::min(1.f,std::hypot(input.forward,input.side));
        const float target=throttle>0.05f ? throttle*limits[limit] : 0.f;
        // Turn along the short arc. Braking takes less time than acceleration.
        if (throttle>0.05f) {
            const float angle=cameraYaw-std::atan2(input.side,input.forward);
            const float turn=std::remainder(angle-yaw,6.2831853f);
            const float maxTurn=std::clamp(55.f/std::max(1.f,speed),1.25f,6.f)*dt;
            yaw=std::remainder(yaw+std::clamp(turn*(1.f-std::exp(-10.f*dt)),-maxTurn,maxTurn),6.2831853f);
        }
        speed=Approach(speed,target,dt*(speed>target?85.f:12.f+speed*.28f));
        // Capture the stopping altitude, avoiding a sharp reversal on release.
        if (input.lift!=0) altitude.reset();
        if (!altitude && input.lift==0) altitude=z+climb*std::abs(climb)/84.f;
        const float wanted=altitude?std::clamp((*altitude-z)*4.f,-5.f,5.f):input.lift*9.f;
        climb=Approach(climb,wanted,dt*42.f);
        if (climb<0 && height>=0 && height<1.4f) {
            climb=std::max(climb,-std::max(0.f,height-1.0f)*4.f);
            altitude=z;
        }
        return trainer::V(-std::sin(yaw)*speed,std::cos(yaw)*speed,climb);
    }
    static bool On(trainer::Trainer& t,const char* id) {
        auto* f=t.Find(id);
        return f && f->on;
    }
    void Body(trainer::Trainer& t,bool flying) {
        namespace A=trainer::A;
        A::SET_PED_GRAVITY(pilot,!flying && !On(t,"player.nogravity"));
        A::SET_ENTITY_HAS_GRAVITY(pilot,!flying && !On(t,"player.entitygravity"));
        A::SET_PED_CAN_RAGDOLL(pilot,!flying && !On(t,"player.noragdoll"));
    }
    void Stop(trainer::Trainer& t) {
        namespace A=trainer::A;
        if (!starting && trainer::Valid(pilot) && A::DOES_ENTITY_EXIST(pilot)) {
            if (!t.Context().inVehicle || !trainer::Same(pilot,t.Context().ped)) {
                A::SET_ENTITY_VELOCITY(pilot,trainer::V(0,0,0));
            }
            Body(t,false);
        }
        enabled=false;pilot={};altitude.reset();speed=climb=0;landing=starting=false;
        trainer::Trainer::Log("Yao Menu: Flight off");
    }
    bool Allowed(trainer::Trainer& t) {
        auto& c=t.Context();
        return trainer::Valid(c.ped) && !c.inVehicle && !On(t,"tp.noclip") && !On(t,"player.freeze") &&
            trainer::A::IS_SCREEN_FADED_IN() && !trainer::A::IS_ENTITY_DEAD(c.ped);
    }
    void Toggle(trainer::Trainer& t) {
        namespace A=trainer::A;
        if (!enabled) {
            if (!starting && trainer::Valid(pilot) && trainer::Same(pilot,t.Context().ped) && Allowed(t) &&
                A::GET_ENTITY_HEIGHT_ABOVE_GROUND(pilot,false)>1.45f) {
                landing=true;landingStart=t.Context().nowMs;
                trainer::Trainer::Log("Yao Menu: Flight landing");
            } else Stop(t);
            return;
        }
        if (landing) {landing=false;altitude.reset();return;}
        for (const auto name:{"SET_PED_GRAVITY","SET_ENTITY_HAS_GRAVITY","SET_PED_CAN_RAGDOLL",
             "GET_ENTITY_COORDS","SET_ENTITY_COORDS","SET_ENTITY_ROTATION","GET_GAMEPLAY_CAM_ROT","GET_ENTITY_HEIGHT_ABOVE_GROUND",
             "SET_ENTITY_VELOCITY","DOES_ENTITY_EXIST","IS_SCREEN_FADED_IN","IS_ENTITY_DEAD"}) {
            if (!shvi::native_exists(name)) {
                enabled=false;
                trainer::Trainer::Log(std::string("Yao Menu: Flight missing ")+name);
                return;
            }
        }
        if (!Allowed(t)) {enabled=false;return;}
        pilot=t.Context().ped;
        auto pos=A::GET_ENTITY_COORDS(pilot,true);
        yaw=A::GET_GAMEPLAY_CAM_ROT(2).z;
        if (!std::isfinite(yaw) || !std::isfinite(pos.z)) {enabled=false;pilot={};return;}
        starting=true;
        trainer::Trainer::Log("Yao Menu: Flight armed");
    }
    void Tick(trainer::Trainer& t,Controls input,bool menuOpen) {
        if (!enabled && !landing) return;
        namespace A=trainer::A;
        auto& c=t.Context();
        if (!trainer::Same(c.ped,pilot) || !Allowed(t)) {Stop(t);return;}
        auto camera=A::GET_GAMEPLAY_CAM_ROT(2);
        auto pos=A::GET_ENTITY_COORDS(pilot,true);
        float height=A::GET_ENTITY_HEIGHT_ABOVE_GROUND(pilot,false);
        if (!std::isfinite(camera.z) || !std::isfinite(pos.z) || !std::isfinite(height)) {Stop(t);return;}
        if (starting) {
            if (menuOpen) return;
            starting=false;
            yaw=camera.z;
            Body(t,true);
            altitude=pos.z;
            if (height<1.5f) {
                // Engage gravity suppression before lifting out of ground locomotion.
                altitude=pos.z+2.5f;
                A::SET_ENTITY_COORDS(pilot,trainer::Add(pos,trainer::V(0,0,.65f)),false,false,false,false,-1.f);
                climb=3.f;
            }
            trainer::Trainer::Log("Yao Menu: Flight on");
        } else {
            Body(t,true);
        }
        if (shvi::native_exists("DISABLE_CONTROL_ACTION")) {
            static const unsigned actions[]={trainer::HashName32("INPUT_MOVE_UD"),trainer::HashName32("INPUT_MOVE_LR"),
                trainer::HashName32("INPUT_JUMP"),trainer::HashName32("INPUT_DUCK"),trainer::HashName32("INPUT_SPRINT"),
                trainer::HashName32("INPUT_COVER")};
            for (auto key:actions) A::DISABLE_CONTROL_ACTION(0,key,false);
        }
        if (landing) {
            if (height<1.32f || c.nowMs-landingStart>60000) {Stop(t);return;}
            input={0,0,-std::clamp((height-1.f)*.32f,.13f,1.f)};
        }
        auto velocity=Motion(c.dt,input,camera.z,pos.z,height);
        // Lock pitch and roll to upright. Only the smoothed heading changes.
        A::SET_ENTITY_ROTATION(pilot,trainer::V(0,0,yaw),2,true);
        A::SET_ENTITY_VELOCITY(pilot,velocity);
    }
};
}
