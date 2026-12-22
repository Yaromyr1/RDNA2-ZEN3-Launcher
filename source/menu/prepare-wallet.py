from pathlib import Path
import shutil
menu=Path(__file__).resolve().parent
root=menu.parents[2]
src=root/'tmp/yao-menu-trainer'
out=root/'tmp/yao-wallet-core'
out.mkdir(exist_ok=True)
for name in ['src','sdk']:shutil.copytree(src/name,out/name,dirs_exist_ok=True)
cm=(src/'CMakeLists.txt').read_text()
end='target_link_libraries(shvi_core PRIVATE shvi_profiles shvi_overlay)'
(out/'CMakeLists.txt').write_text(cm[:cm.index(end)+len(end)]+'\n')
p=out/'src/games/gta6/gta6_profile.cpp'
s=p.read_text(encoding='utf8')
where='std::int32_t WalletLimit(std::int32_t set) { return SehWalletLimit(set); }'
bind='    engine.Bind<std::int64_t(std::int32_t)>(EngineHash("VI_CASH"), &Cash);'
assert s.count(where)==s.count(bind)==1
p.write_text(s.replace(where,where+'\n'+(menu/'wallet.inc').read_text()).replace(bind,bind+'\n    engine.Bind<std::int64_t(std::int64_t, bool)>(EngineHash("YAO_SET_WALLET"), &YaoWallet);'),encoding='utf8')
# Consume the axes and common game actions used for controller navigation.
ui=out/'src/games/gta6/vi_ui_adapters.h'
s=ui.read_text(encoding='utf8')
marker='14> kMenuControls{{'
assert s.count(marker)==1
ui.write_text(s.replace(marker,'''21> kMenuControls{{
    Joaat("INPUT_MOVE_LR"), Joaat("INPUT_MOVE_UD"), Joaat("INPUT_VEH_MOVE_LR"),
    Joaat("INPUT_VEH_MOVE_UD"), Joaat("INPUT_SPRINT"), Joaat("INPUT_JUMP"), Joaat("INPUT_COVER"),'''),encoding='utf8')

# Keep creation-time queue capture if the optional late-attach observer cannot allocate.
overlay=out/'src/core/overlay_d3d12.cpp'
code=overlay.read_text(encoding='utf8')
hook="        st = MH_CreateHook(h.target, h.detour, h.orig);"
assert code.count(hook)==1
overlay.write_text(code.replace(hook,hook+"""
        if (h.target == t.execute && st == MH_ERROR_MEMORY_ALLOC) {
            SHVI_LOG("overlay: ExecuteCommandLists fallback unavailable (%s); keeping swap-chain creation hooks",
                     MH_StatusToString(st));
            continue;
        }"""),encoding='utf8')
