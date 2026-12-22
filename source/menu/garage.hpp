// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include "trainer.hpp"
#include <fstream>
#include <sstream>
#include <windows.h>

namespace yao {
// Each id is a digest of an archived save containing the entire original car.
// No game pointers or model-only substitutes are persisted by this menu.
class Garage {
    using u32=std::uint32_t;
    std::string dir,revision;
    std::vector<std::string> ids;
    int armed=-1;
    u32 armedAt=0;
public:
    int choice=0;
    u32 current=0;
    std::string active;
    std::vector<std::string> names;
    bool Load(std::string path) {
        *this=Garage{};
        if (path.empty()) return false;
        std::ifstream file(path+"garage-index.txt");
        std::string signature,label,id;
        u32 serial=0;
        auto digest=[](const std::string& s) {
            return s.size()==64 && s.find_first_not_of("0123456789abcdef")==std::string::npos;
        };
        if (!(file>>signature>>revision>>serial) || signature!="YAO1" || !digest(revision) ||
            !serial || serial==UINT32_MAX || !std::getline(file>>std::ws,active)) return false;
        while (file>>id) {
            if (!digest(id) || !std::getline(file>>std::ws,label) || label.size()>90 || names.size()>=4096) return false;
            ids.push_back(id);
            names.push_back(label);
        }
        if (!file.eof()) return false;
        current=serial;
        dir=path;
        return true;
    }
    bool Pending() const {
        return current && GetFileAttributesA((dir+"garage-request.txt").c_str())!=INVALID_FILE_ATTRIBUTES;
    }
    bool Armed(u32 now) const { return armed>=0 && armed==choice && now-armedAt<=6000; }
    void Disarm() { armed=-1; }
    bool RecordAddition(u32 incoming) {
        // After the game saves the new vehicle, archive it and return the prior active car.
        if (!current || !incoming || incoming==UINT32_MAX || incoming==current || Pending()) return false;
        return Queue(incoming,revision);
    }
    bool Queue(u32 expected,const std::string& target) {
        auto path=dir+"garage-request.txt";
        std::ofstream out(path+".tmp",std::ios::trunc);
        out<<revision<<" "<<expected<<" "<<target<<"\n";
        out.close();
        return out && MoveFileExA((path+".tmp").c_str(),path.c_str(),MOVEFILE_WRITE_THROUGH);
    }
    std::string Request(u32 live,u32 now) {
        if (!current || live!=current) return "Active car changed. Save and refresh first.";
        if (Pending()) return "Swap already queued.";
        if (choice<0 || size_t(choice)>=ids.size()) return "No other cars saved.";
        if (armed!=choice || now-armedAt>6000) {
            armed=choice; armedAt=now;
            return "Select again. Save and restart required.";
        }
        if (now-armedAt<350) return "Confirm the selected car.";
        Disarm();
        if (!Queue(current,ids[choice])) return "Cannot queue swap. No change.";
        return "Swap queued. Choose Save and Restart.";
    }
    std::string Restart() {
        if (!Pending()) return "Add or queue a car first.";
        if (Waiting()) return "Waiting for a new autosave. Select Cancel to stop.";
        std::ofstream out(dir+"restart-"+std::to_string(GetCurrentProcessId())+".txt",std::ios::trunc);
        out<<revision;
        out.close();
        return out?"Waiting for autosave before restarting.":"Restart unavailable. Save and restart manually.";
    }
    bool Waiting() const {
        return current && GetFileAttributesA((dir+"restart-"+std::to_string(GetCurrentProcessId())+".txt").c_str())!=INVALID_FILE_ATTRIBUTES;
    }
    std::string Cancel() {
        Disarm();
        if (!Pending()) return "No pending swap.";
        if (Waiting() && !DeleteFileA((dir+"restart-"+std::to_string(GetCurrentProcessId())+".txt").c_str()))
            return "Restart already processing.";
        return DeleteFileA((dir+"garage-request.txt").c_str())?"Swap cancelled.":"Could not cancel swap.";
    }
};
}
