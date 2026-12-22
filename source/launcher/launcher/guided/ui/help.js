// YAO launcher help. Keys mirror the settings model so the help follows each control.
(() => {
  "use strict";
  const descriptions = {
    game_dir: "Game folder|Choose the folder containing game_scarlett_master.exe. Browse opens the folder picker. YAO checks the folder before you continue.",
    resolution: "Screen resolution|The size of the finished picture. Start with your monitor’s size. A smaller size can run faster but may look softer.",
    graphics_preset: "Graphics card preset|Pick your Radeon model to load its starting resolution, FSR mode, game profile and object distance. Each card remembers your edits. Reset preset restores that card’s starting settings. Changing the preset leaves hardware detection alone.",
    "family.Auto": "Automatic detection|YAO reads your graphics card and picks a matching version of the game software. Use this if you’re unsure which card you have.",
    "family.RX 6000": "RX 6000 series|Use the standard launcher settings for newer Radeon cards. Choose this manually if Auto picked the wrong card.",
    "family.RX 500": "RX 500 series|Support for cards such as the RX 580 is unfinished. Expect very low frame rates, missing graphics or crashes. This version is for testing only.",
    "profile.Series S": "Series S|Uses the game’s lighter console settings. Start here if you see pauses, have little video memory or want more frames per second.",
    "profile.Series X": "Series X|Asks the game to use the more demanding console settings. It can show more detail but needs more video memory.",
    "input_mode.Keyboard and mouse": "Keyboard and mouse|Use the mouse to aim and the keyboard to move. Open the key list below to change what each key does.",
    "input_mode.Controller": "Controller|Play with a gamepad. You can adjust how easily the sticks start moving and how quickly they respond below.",
    "input_mode.Automatic": "Automatic switching|Switch between keyboard and gamepad as you play. If prompts keep changing, choose a single device instead.",
    "input_mode.Use runtime setting": "Use the game’s setting|Leave the choice of input device to the software running the game. Choose a device here if the wrong prompts appear.",
    "controls.sensitivity": "Mouse sensitivity|How far the camera turns when you move the mouse. Lower it for finer aiming, or raise it to turn faster.",
    left_deadzone: "Left stick dead zone|How far you move the stick before the character moves. Raise it if the character drifts. A negative value reduces the game’s built-in dead zone.",
    right_deadzone: "Right stick dead zone|How far you move the stick before the camera turns. Raise it if the camera moves on its own. Negative values make small movements register sooner.",
    left_sensitivity: "Left stick sensitivity|Changes how strongly the game responds to movement of the left stick. A lower value gives you finer control.",
    right_sensitivity: "Right stick sensitivity|Changes how quickly the camera turns as you move the right stick. Try a lower value if you aim past your target.",
    "fsr.native": "Native AA|Draws at full screen resolution and uses FSR to smooth jagged edges. It uses more graphics power than the upscaling options.",
    "fsr.off": "FSR off|Uses the game’s own picture without FSR. This also switches off YAO frame generation and Frame Rate Squeezer.",
    "fsr.ultra-quality": "Ultra Quality|Draws a little below full resolution and enlarges the picture. Keeps fine detail when you have some graphics power to spare.",
    "fsr.quality": "Quality|Draws a smaller picture and uses FSR to fill the screen. A good choice if you care about clear edges and distant detail.",
    "fsr.balanced": "Balanced|Uses a smaller starting picture than Quality to help the game run faster. A useful starting point for busy city areas.",
    "fsr.performance": "Performance|Draws fewer pixels before enlarging the picture. Try it when Balanced is still slow. Fine details can look softer.",
    "fsr.ultra-performance": "Ultra Performance|Uses the smallest starting picture. It saves the most drawing work but can blur details or make thin objects shimmer.",
    cap: "Frame rate|FPS means frames per second. A steady limit can make motion feel more even. Start at 30 if the game struggles to stay smooth.",
    adaptiveCap: "Target FPS|How many pictures you want to see each second, including generated frames. Try 30 first. A higher target cannot guarantee smoother play.",
    freeCap: "Uncapped|Lets the game draw as many frames as it can. Speed can vary from scene to scene. Switch this off to choose a steady limit.",
    texture: "Texture quality|How much fine detail you see on surfaces like roads, clothes and signs. Lowering this can reduce pauses when video memory is full.",
    hair_gpu_memory_budget: "Hair detail|How much video memory the game can spend on hair. A smaller amount frees space for the rest of the scene. Game setting lets the game decide.",
    amd_antilag: "AMD Anti-Lag 2|Tries to shorten the delay between moving a control and seeing a response. Requires the optimized version and frame generation off.",
    fg_blur: "Stronger motion blur|Uses 1.5× strength and a limit of 24 on the real frames used for Adaptive FG, including when enabled in Squeezer. This can soften fast pans and moving text. Custom blur settings take priority. Turn it off for sharper motion.",
    disable_motion_blur: "Allow motion blur|Adds a streaking effect to fast movement. Leave it on if camera turns feel choppy, or turn it off for clearer moving objects.",
    sharpening: "FSR sharpening|Makes edges look more defined after the picture is enlarged. Lower it if you see bright outlines or grain.",
    object_detail: "Object detail distance|Choose how far away models keep fine detail. Squeezer manages this distance and restores your selection when you leave that mode.",
    shadow_soft_shadows: "Soft shadows|Controls the softness of shadow edges. Higher settings can look more natural but take longer to draw.",
    directional_shadow_quality: "Sun shadows|How detailed outdoor shadows are. Lower this if the game slows down on bright streets.",
    ssro_sample_count: "Reflection and shadow samples|How many times the game checks nearby pixels for reflections and small shadows. More checks can reduce grain but take more time.",
    mirror_quality: "Mirror quality|How clearly the game draws reflections in mirrors. Lower it to spend less graphics power on reflections.",
    grass_lod: "Grass detail distance|How far away detailed grass appears. Lower values reduce drawing work in parks and countryside.",
    small_cull_threshold: "Hide tiny objects|Squeezer turns this off during play. Otherwise this allows the game to skip objects that look very small on screen. Larger values can improve speed but make distant objects appear suddenly.",
    lighting_quality: "Lighting quality|Controls how much detail goes into light and shade. Reduce this if brightly lit scenes run slowly.",
    water_lighting_quality: "Water lighting|Controls how light appears on water. Lower it if waterfront scenes slow down.",
    particle_quality: "Particles|Controls effects such as sparks, smoke and dust. Lower it if action scenes slow down.",
    decal_quality: "Decals|How detailed surface marks like dirt and tire tracks look. Lowering it may save some graphics memory.",
    subsurface_scatter_quality: "Light through skin|Simulates light spreading under surfaces such as skin. Higher values can soften harsh-looking faces in close-ups.",
    yao_engine: "YAO runtime|The software that runs the game on your PC. Use RX 6600 Optimized for that card or Universal for compatibility. Adaptive FG and Squeezer choose their own version.",
    cpuMode: "CPU mode|Standard divides graphics work among CPU threads. Direct uses fewer extra threads. Hybrid also prepares textures early and changes how work is shared when you aim. Frame generation picks a mode automatically. You can still limit CPU threads to leave room for other apps.",
    stream_budget: "Stream budget|Both Squeezer modes use the same budget. On detected RX 6000 cards, Auto uses one third of the available GPU budget up to the standard streaming limit. Choose a custom MiB value to override it.",
    card_budget: "GPU budget|Leave room for Windows. With automatic card selection, Squeezer adapts the standard 8 GB preset to detected RX 6000 memory. Enter a custom MiB value for a fixed budget.",
    preload_threads: "Pipeline workers|These workers prepare drawing instructions, mostly while the game loads. They wait when there is no work. We recommend eight on the RX 6600. Squeezer keeps your chosen count throughout the session.",
    shader_compatibility: "AMD shader compatibility|Uses adjustments for the small graphics programs that draw the game. Keep this on if your AMD card has trouble showing some effects.",
    preload_shaders: "Prepare graphics files only|The next launch prepares graphics files and then exits. Turn this off again when you want to play.",
    frame_generation: "Frame mode|Off shows only frames the game draws. 2× adds a picture between frames. Adaptive FG adds pictures when needed. Squeezer tunes real FPS first and lets you turn off generation. Adaptive FG uses Hybrid on the RX 6600 at 1080p. Squeezer and 2× use Standard. Limiting CPU threads takes priority. Extra frames can add delay or visual errors.",
    squeeze_all: "Reach FPS at all costs|Squeezer lowers effects first. Texture changes begin beyond 2,000 world units. It finishes each band before moving closer, with longer waits as it approaches the player. Global object distance and small-object culling change last.",
    squeeze_factor: "De-escalation factor|Multiplies the pause between texture cuts in each closer distance band. A higher factor keeps the closest detail for longer while the game is below target. This does not change the initial effects ramp.",
    squeeze_lower_scale: "Slightly lower internal resolution|Uses 1200×672 for the 1080p FSR Quality output on the tested build. This option can soften fine detail.",
    squeeze_assistance: "Squeezer frame generation|Real Frames Only shows game frames. Adaptive FG fills gaps towards the selected output target. 2× Frame Generation adds a midpoint when history is valid and uses the target for real FPS.",
    squeeze_floor: "Distant texture range|Full distance preserves effects and texture requests. Balanced and Maximum effort reduce effects before adjusting textures beyond 2,000, 1,536, 1,024, 768, 512, 384 and 256 units. They keep the last extra texture level. Reach FPS at all costs can go closer.",
    early_texture_placement: "Early texture placement|Gets surfaces ready in graphics memory sooner to reduce loading pauses. Available with RX 6600 Optimized and frame generation off.",
    buffer_lookup: "CPU buffer lookup|Remembers where graphics data is stored so the processor spends less time searching. Some graphics modes and Runtime Refresh pause this feature.",
    retain_pipelines: "Keep drawing instructions ready|Keeps familiar graphics instructions handy so they can be reused quickly. It can use more memory.",
    route_preload: "Route preload|Prepares known drawing instructions from recorded routes before you reach those areas. This can make loading longer and reduce pauses during play.",
    reduce_pipeline_hitches: "Shorter wait for graphics|Keeps moving when a drawing instruction takes too long to prepare. Parts of the scene may briefly disappear.",
    adaptive_texture_cache: "Adaptive texture caching|Keeps recently used surfaces ready when memory is available. Releases space as memory fills. Squeezer manages its own cache.",
    texture_cache_reserve: "Texture cache reserve|How much space can be kept for surfaces you might see again. Auto adjusts to free memory. Lower it if the card is running out of space.",
    long_session_memory: "Long-session memory|Leaves extra graphics memory free for extended play by using tighter limits. It can make textures load again more often.",
    gpu_recovery: "Runtime Refresh|Frees unused graphics memory without restarting the game. Use it if play slows down over time. It can cause a short pause and needs frame generation off.",
    recovery_key: "Refresh key|Press this key while playing to free unused graphics memory. Choose a key you do not use in the game. There is a 30-second wait between refreshes.",
    recovery_auto: "Automatic recovery|Frees unused memory after 30 seconds of high memory use. It waits five minutes before trying again.",
    gpu_profiler: "GPU profiler|Records how long graphics work takes to help diagnose slowdowns. It can slow down the game. Leave it off for normal play.",
    yao_menu: "In-game YAO menu|Opens extra game tools while you play. Enable it to use the traffic option. The shortcut is shown beside this setting.",
    traffic_density: "Traffic density|Choose the fraction of normal moving and parked vehicle population. Requires the YAO menu.",
    npc_density: "NPC density|Choose the fraction of normal pedestrian population. This experimental control requires the YAO menu.",
    phone_systems: "Phone Systems|Adds the browser and YouTube to the in-game phone. Choose Off or 2× for frame mode to use it.",
    fullscreen: "Fullscreen|Opens the game across the screen. Press Alt + Enter while playing to switch display modes.",
    third_person: "Third-person view|Starts the camera behind your character so you can see them on screen.",
    shader_path: "Shader cache|Where YAO stores prepared graphics programs so later launches can reuse them. Leave it blank to use the usual folder.",
    pipeline_path: "Pipeline cache|Where YAO saves prepared drawing instructions. Choose a fast drive with free space. Changing the path does not move existing files.",
    autoUpdate: "Automatic updates|Checks for new launcher versions and downloads them when you open YAO. A verified update can install after YAO closes.",
    "look.Fast": "Recommended|Starts with the card preset at 720p and avoids the extra cost of the 1080p FSR route.",
    "look.FSRFast": "FSR 3.1 Performance|Starts at 960 × 540 and upscales to 1080p. This is the lightest FSR preset.",
    "look.Everyday": "FSR 3.1 Balanced|Uses a higher render scale than Performance and upscales to 1080p.",
    "look.Sharp": "FSR 3.1 Quality|Renders at 1280 × 720 and upscales to 1080p. Choose it when the card has room for more detail.",
    pol_card: "Graphics card preset|Auto uses the detected RX 500 model. A manual preset applies settings for the selected model.",
  pol_warm: "Prepares recorded startup pipelines before play.",
  pol_scale: "Upscaler|Changes how much of the picture the game draws before filling the screen. Title uses the game’s own method. FSR uses a different method that can look sharper.",
    pol_output: "Game resolution|Sets the finished picture size when using the game’s own scaling. In FSR modes YAO uses 1920 × 1080 instead.",
    pol_fg: "Frame mode|2× interpolates on the same GPU. Adaptive uses real FPS to decide when to interpolate. Squeezer lowers distant texture detail first with optional frame generation.",
    pol_squeeze_factor: "Distance response|Each closer texture band waits this much longer before lowering detail.",
    pol_squeeze_population: "Traffic and NPC density|Allows Squeezer to reduce ambient spawning below your chosen density when FPS stays low. Enable the YAO Menu in In-game features.",
    squeeze_population: "Traffic and NPC density|Allows Squeezer to reduce ambient spawning below your chosen density when FPS stays low. Enable the YAO Menu in In-game features.",
    pol_assistance: "Squeezer frame generation|Choose real frames, adaptive interpolation or fixed 2× while Squeezer manages streamed textures.",
    pol_target: "Target FPS|Adaptive interpolation and Squeezer use this target. When your base FPS cap is lower, they use that cap.",
    pol_cpu_mode: "Zen 3 CPU mode|Auto selects a worker plan based on this CPU and the available memory. The other choices adjust graphics and background work for PolarisDawn1.",
    pol_floor: "Pause extra frames|Stops adding pictures when the real frame rate falls below this number. Helps avoid distorted movement at low speed.",
    pol_cap: "Base FPS cap|Limits how many frames the game draws per second before extra pictures are added. A steady cap can even out motion.",
    pol_aim: "Aim button|Choose which mouse button acts like the left controller trigger. Off removes this shortcut.",
    pol_fire: "Shoot button|Choose which mouse button acts like the right controller trigger. Off removes this shortcut.",
    pol_stick: "Right stick click|Choose the mouse button that works like pressing the right thumbstick down.",
    pol_native: "Native mouse aiming|Uses mouse movement directly for aiming. Turn it off if you prefer the feel of a controller stick.",
    pol_invert: "Invert vertical movement|Moving the mouse up makes you look down, and moving it down makes you look up.",
    pol_clip: "Keep cursor inside game|Prevents the mouse pointer from slipping onto another screen while you play.",
    pol_texture: "Texture limit|Restricts the size of pictures on objects. Smaller limits save video memory but can make surfaces blurry. Adaptive lets YAO decide.",
    pol_filter: "Anisotropic filtering|Keeps surfaces like roads sharper when viewed at an angle. Higher values take more graphics work.",
    pol_bias: "Texture detail preference|A negative value selects sharper textures sooner and may cause shimmer. A positive value favors softer textures that use less memory.",
    pol_sharp: "CAS sharpening|Adds contrast around edges to make the picture look clearer. Reduce it if you notice grain or outlines.",
    pol_lighting: "Ambient light|Adjusts brightness in areas away from direct light. Raise it if shadows look too dark.",
    pol_sun: "Sun shadows|Draws shadows from sunlight. Switching this off can improve speed outdoors.",
    pol_detail: "Distant detail|Reduces detail and effects far from the camera. This can help slower cards keep up.",
    pol_vram: "Video memory|Limits how much memory YAO asks the graphics card to use. Auto uses the card YAO found on this PC.",
    pol_stream: "Stream budget|Space for scenery that loads as you move. Leave it on Auto if you are unsure. Too much can cause pauses.",
    pol_memory: "System memory|Controls how much of the PC’s main memory YAO tries to use. Conservative leaves more room for Windows.",
    pol_storage: "Game drive|Choose SSD for a solid-state drive or HDD for a mechanical hard drive. This helps YAO plan how to load files.",
    pol_workers: "Pipeline workers|How many processor tasks prepare graphics instructions at once. Auto chooses a starting number for this PC.",
    pol_stage: "Texture uploads|Temporary space for sending surfaces to the graphics card. A larger space can speed up loading but uses more memory.",
    pol_boost: "Multicore rendering|Shares graphics and loading work across several processor cores. Turn it off if you suspect it causes instability.",
    pol_lookup: "Remember buffer locations|Saves the location of recently used graphics data so YAO can find it faster.",
    pol_reuse: "Reuse graphics data|Uses the same block of graphics memory for overlapping requests. Turn this off if you see broken shapes or colors.",
    pol_relay2: "Alternate transfers|Lets the graphics card handle extra copying tasks. Experimental. Turn this off if walls disappear or objects stretch.",
    pol_half_shadow: "Half-rate shadows|Draws some shadows every other frame to save time. If shadows flicker, turn this off.",
    pol_placement: "GPU memory placement|Chooses how YAO stores data on the graphics card. Standard is the safest starting point. B and C are experiments for 8 GB cards.",
    pol_full_book: "Prepare all recorded graphics|Prepares every known combination of drawing instructions. The first pass can take hours. Leave it off for a shorter startup.",
    pol_guard: "Memory guard|Stops the game if memory gets dangerously low. This can protect the PC from freezing, but unsaved progress can be lost.",
    pol_menu: "YAO menu on RX 500|Adds in-game tools and enables the traffic and NPC density settings.",
    pol_full: "Fullscreen on RX 500|Start with the game covering the screen. Use the fullscreen hotkey in Controls to switch between fullscreen and a window.",
    liveFg: "Frame generation this session|Temporarily changes extra frames while the game is open. You cannot go above the mode chosen at launch.",
    liveLight: "Light this session|Temporarily changes brightness in shaded areas. Startup returns to the value chosen before launch.",
    liveTex: "Textures this session|Temporarily limits the size of surface pictures. Smaller sizes can save video memory.",
    hotkey_settings:"Settings overlay|Opens the game settings panel while you play.",
    hotkey_performance:"Performance overlay|Shows the game’s speed while you play. Real FPS counts frames drawn by the game. FG FPS counts extra pictures.",
    hotkey_perspective:"First-person view|Switches the camera to show the view through your character’s eyes.",
    hotkey_cursor:"Mouse capture|Switches between controlling the game with the mouse and using the pointer outside it.",
    hotkey_vehicle_camera:"Vehicle camera|Changes whether the camera moves back behind the vehicle while driving.",
    hotkey_on_foot:"On-foot mouse mode|Forces the mouse to use the controls for walking around. Try this if aiming still feels like driving after leaving a vehicle.",
    modPlayers:"Co-op players|Choose how many people can play together using this mod. This setting applies when you start the game.",
    modEnable:"Enable a mod|Lets this mod run code when the game starts. Only enable mods you trust. Disable it to keep the files without running them.",
    modRemove:"Remove a mod|Removes the launcher’s copy of the mod. Your original file stays where you imported it from.",
    modsBtn:"Mods|Manage optional changes to the game. Only use files you trust. You can turn individual mods off here.",
    dataButton:"My Data|Find your game folder, saves and prepared graphics files for this launcher. You can change where YAO keeps its graphics files.",
    updates:"Updates|Connect to the private release page, choose automatic updates or check for a new version.",
    modTitle:"Mods|Adds optional changes from other creators. Mods can run code on your PC. Only import files you trust. Adaptive FG and Squeezer require mods to be disabled.",
    updatesTitle:"Private updates|Connect this PC to the private release page to check for newer versions. You can still use the launcher without connecting.",
    cacheTitle:"Saved graphics files|YAO keeps prepared graphics work on disk to reuse it later. These files are separate from your game saves.",
    savesTitle:"Game saves|This folder stores progress for this copy of the launcher. Opening it does not change the files.",
    installTitle:"Game installation|Where the game itself is stored. You can change this location in Setup.",
    prep:"Automatic shader preparation|Prepares small programs used by the graphics card. The first launch can take longer. YAO reuses completed files later.",
    launchLogDetails:"Launch log|Records what happened when the game started. Check it if the game closes or a setting does not work.",
    refreshRuntime:"Runtime Refresh|Free unused graphics memory now. The game may pause briefly. Wait at least 30 seconds before using it again.",
    performancePanel:"Performance panel|Shows how fast the game is running while you play. Use it to see whether a graphics change helped."
  };
  descriptions.pol_traffic_density = descriptions.traffic_density;
  descriptions.pol_npc_density = descriptions.npc_density;
  const actions = {
    right_stick_mouse:"Let the mouse act as the controller’s right stick.",
    left_stick_drag:"Use a mouse drag to move the virtual left stick.",
    right_stick_drag:"Use a mouse drag to move the virtual right stick.",
    flight_yaw_left:"Turn the nose of the aircraft left.",flight_yaw_right:"Turn the nose of the aircraft right.",
    flight_pitch_up:"Point the aircraft’s nose up.",flight_pitch_down:"Point the aircraft’s nose down.",
    flight_roll_left:"Tilt the aircraft left.",flight_roll_right:"Tilt the aircraft right.",
    flight_gear:"Raise or lower the landing gear.",flight_fire:"Fire the aircraft’s weapon.",
    flight_throttle_up:"Increase engine power while flying.",flight_throttle_down:"Reduce engine power while flying.",
    focus:"Focus on a target.",view:"Use the controller’s View button.",enter_vehicle:"Get into a nearby vehicle.",
    radio_wheel:"Open the station selector in a vehicle.",weapon_wheel:"Open the weapon selector.",
    melee:"Attack at close range.",handbrake:"Pull the parking brake while driving.",
    aim_key:"Use the gamepad’s aim trigger from your keyboard.",shoot_key:"Use the gamepad’s fire trigger from your keyboard."
  };
  const tip=document.createElement("div");
  tip.className="explanation";
  tip.id="explanation";
  tip.setAttribute("role","tooltip");
  tip.hidden=true;
  const title=document.createElement("strong"),body=document.createElement("p");
  tip.append(title,body);
  let anchor=null,pinned=false,timer,serial=0;
  const entries=new WeakMap();
  function close(){
    clearTimeout(timer);
    if(anchor)anchor.setAttribute("aria-expanded","false");
    tip.hidden=true;
    anchor=null;
    pinned=false;
  }
  function position(){
    if(!anchor)return;
    if(!anchor.isConnected || !anchor.getClientRects().length){close();return;}
    const b=anchor.getBoundingClientRect(), gap=7;
    const w=tip.offsetWidth,h=tip.offsetHeight;
    const top=b.top-h-gap>=10 ? b.top-gap-h : b.bottom+gap;
    if(b.bottom<0 || b.top>innerHeight){close();return;}
    tip.style.left=Math.max(10,Math.min(innerWidth-10-w,b.left+b.width/2-w/2))+"px";
    tip.style.top=Math.max(10,Math.min(innerHeight-h-10,top))+"px";
  }
  function show(button,lock=false){
    if(anchor!==button)close();
    clearTimeout(timer);
    anchor=button;
    pinned=lock;
    const [heading,content]=entries.get(button)().split("|");
    featureText(title,heading);
    featureText(body,content);
    const interactive=!!tip.querySelector(".sqJump");
    tip.setAttribute("role",interactive ? "group" : "tooltip");
    // A modal dialog sits above the document. Its own help belongs inside it.
    const root=button.closest("dialog") || document.body;
    if(tip.parentElement!==root)root.append(tip);
    button.setAttribute("aria-expanded","true");
    tip.hidden=false;
    position();
  }
  function deferClose(){
    clearTimeout(timer);
    if(!pinned)timer=setTimeout(()=>{if(!tip.matches(":hover,:focus-within") && !anchor?.matches(":hover,:focus-visible"))close();},180);
  }
  tip.addEventListener("keydown",e=>{
    if(e.key==="Tab" && e.shiftKey && e.target===tip.querySelector(".sqJump") && anchor){
      e.preventDefault();anchor.focus();
    }
  });
  tip.addEventListener("pointerenter",()=>clearTimeout(timer));
  tip.addEventListener("pointerleave",deferClose);
  document.addEventListener("pointerdown",e=>{
    if(anchor && !anchor.contains(e.target) && !tip.contains(e.target))close();
  },true);
  document.addEventListener("keydown",e=>{
    if(anchor && e.key==="Escape"){
      e.preventDefault();e.stopImmediatePropagation();
      if(tip.contains(e.target))anchor.focus();
      close();
    }
  },true);
  document.addEventListener("focusin",e=>{if(anchor && !anchor.contains(e.target) && !tip.contains(e.target))close();},true);
  document.addEventListener("close",e=>{if(anchor && e.target.contains(anchor))close();},true);
  document.addEventListener("toggle",()=>{if(anchor)position();},true);
  window.addEventListener("resize",position);
  window.addEventListener("scroll",position,true);

  function attach(control,key,where){
    const get=typeof key==="function"?key:()=>descriptions[key];
    if(!get())throw new Error("No plain-language help for "+key);
    const button=document.createElement("button");
    button.className="ask";
    button.type="button";
    button.textContent="?";
    button.id="help-"+(++serial);
    button.setAttribute("aria-expanded","false");
    button.setAttribute("aria-controls",tip.id);
    entries.set(button,get);
    const text=document.createElement("span");
    text.hidden=true;text.id="answer-"+serial;
    const refresh=()=>{
      const [heading,content]=get().split("|");
      text.textContent=content;
      button.setAttribute("aria-label","What is it? "+heading);
    };
    refresh();
    control.dataset.help=button.id;
    button.setAttribute("aria-describedby",text.id);
    control.setAttribute("aria-describedby",[control.getAttribute("aria-describedby"),text.id].filter(Boolean).join(" "));
    button.append(text);
    where(button);
    button.addEventListener("pointerenter",e=>{
      if(e.pointerType!=="touch" && !pinned)show(button);
    });
    button.addEventListener("pointerleave",deferClose);
    button.addEventListener("focus",()=>{if(button.matches(":focus-visible"))show(button);});
    button.addEventListener("blur",e=>{if(anchor===button && !tip.contains(e.relatedTarget))close();});
    button.addEventListener("keydown",e=>{
      const link=tip.querySelector(".sqJump");
      if(anchor===button && link && e.key==="Tab" && !e.shiftKey){
        e.preventDefault();link.focus();
      }
    });
    button.addEventListener("click",e=>{
      e.preventDefault();e.stopPropagation();
      if(anchor===button && pinned)close();else show(button,true);
    });
    return refresh;
  }

  function wrap(node,kind,button){
    const box=document.createElement("div");
    box.className=kind;
    node.before(box);box.append(node,button);
  }
  function mod(row){
    const players=row.querySelector("select");
    if(players)attach(players,"modPlayers",b=>players.after(b));
    const [toggle,remove]=row.querySelectorAll(".btn");
    attach(toggle,"modEnable",b=>toggle.after(b));
    attach(remove,"modRemove",b=>remove.after(b));
  }
  let featureText;
  function install(renderFeatureText){
    featureText=renderFeatureText;
    document.body.append(tip);
    const info=document.createElement("p");
    info.className="howTo";
    info.innerHTML='<span aria-hidden="true">?</span> Hover, focus or click a question mark to learn what a setting does.';
    document.querySelector(".step-nav .nav-foot").before(info);
    for(const control of document.querySelectorAll("input,select,[data-bind],[data-family],[data-look]")){
      if(control.dataset.help)continue;
      const {config,bind,family,look}=control.dataset;
      const key=config||bind||control.id;
      if(control.type==="radio" || family || look){
        const group=family ? "family."+family : look ? "look."+look : key+"."+control.value;
        attach(control,group,b=>wrap(control.closest("label")||control,"choiceItem",b));
      }else if(control.type==="checkbox"){
        attach(control,key,b=>wrap(control.closest("label"),key==="freeCap"?"freeItem":"toggleItem",b));
      }else if(bind && bind!=="recovery_key"){
        const name=control.previousElementSibling.firstChild.textContent.trim();
        const action=bind.slice(9);
        const detail=actions[action]|| (action.startsWith("dpad_") ? "Press "+action.slice(5)+" on the controller’s directional pad." : "Choose the key or mouse button for “"+name+"”.");
        attach(control,bind.startsWith("controls.") || bind.startsWith("pol_hotkey_")
          ?()=>name+"|"+detail+" Select the shortcut to change it or remove the binding.":bind,b=>control.after(b));
      }else if(key==="gpuMiB" || key==="streamMiB"){
        const owner=control.previousElementSibling;
        control.dataset.help=owner.dataset.help;
        control.setAttribute("aria-describedby",owner.getAttribute("aria-describedby"));
      }else{
        const label=control.labels?.[0]||document.querySelector('label[for="'+control.id+'"]');
        const update=attach(control,key==="cap"?()=>descriptions[control.closest("#adaptiveSlot")?"adaptiveCap":"cap"]:key,b=>{
          // Keep the refresh label as the direct sibling used by key capture.
          if(bind)control.after(b);
          else if(label)wrap(label,"helpLabel",b);
          else control.after(b);
        });
        if(key==="cap")new MutationObserver(update).observe(label,{childList:true});
      }
    }
    for(const id of ["dataButton","modsBtn","updates"]){
      attach(document.getElementById(id),id,b=>wrap(document.getElementById(id),"toolPair",b));
    }
    for(const id of ["modTitle","updatesTitle","savesTitle","cacheTitle","installTitle","refreshRuntime"]){
      const item=document.getElementById(id);
      attach(item,id,b=>item.after(b));
    }
    const prep=[...document.querySelectorAll(".field>b")].find(b=>b.textContent==="Automatic shader preparation");
    if(prep)attach(prep,"prep",b=>prep.after(b));
    for(const details of document.querySelectorAll("details")){
      const summary=details.querySelector(":scope>summary");
      if(!summary)continue;
      const name=summary.firstChild.textContent.trim() || summary.textContent.trim();
      const topics={
        "Current settings":"Quickly check your selections without leaving this step. Open Review & play for the full list.",
        "Advanced graphics":"These options apply across presets. Frame Rate Squeezer makes this section read-only. Choose another frame mode in Special Features to edit your settings.",
        "All launch details":"Check which features are turned on or temporarily paused. Pick a step on the left to change those settings.",
        "What did YAO detect?":"Shows the processor, memory, screen and graphics card Windows reports. Scan again to refresh this information.",
        "Motion blur, input delay & hair":"Control how movement looks, how quickly the game responds and how much memory goes into hair detail.",
        "Sharpening & object detail":"Change how clear edges look and how much detail you see far away.",
        "Launch log":"Read messages from the launcher or open the log folder to investigate a problem.",
        "Memory budgets":"These limits help the game leave enough video memory for Windows and other programs. MiB is a unit of memory.",
        "Pipelines & shaders":"Graphics instructions the game prepares to draw each scene. Preparing them early can reduce pauses later.",
        "Graphics & pipeline tools":"Controls when drawing instructions and textures are prepared. Some options are only available with frame generation off.",
        "Runtime Refresh & recovery":"Free unused video memory manually or let YAO try when memory runs low.",
        "Texture cache & memory":"Choose how much graphics data to keep for later use. The active frame mode may take over these settings.",
        "Diagnostics":"Record extra timing information to investigate slow frames.",
        "Live RX 500 settings":"Apply temporary changes without restarting. They last only until the game closes.",
        "Keyboard & mouse bindings":"Select an action’s button and press a new key or mouse button. Default restores the original shortcut.",
        "Launcher hotkeys":"Choose keys for YAO tools you can use while playing.",
        "RX 500 hotkeys (fixed)":"These shortcuts are built into the RX 500 version and cannot be changed here.",
        "Controller sensitivity & dead zones":"Adjust how much you need to move each stick and how quickly it responds."
      };
      if(topics[name]){
        attach(summary,()=>name+"|"+topics[name],b=>{wrap(details,"topic",b);});
      }
    }
  }
  window.YaoHelp={install,close,mod};
})();



