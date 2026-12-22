"""Remote survival regression. Isolated game/server/compositor; no credentials.

Requires a built native mod, prepared read-only resources, a disposable fixture
world containing the origin chunks, and sway for an unfocused headless display.
The supplied world is copied, never opened in place.
"""
import argparse, asyncio, ctypes, json, math, os, pathlib, select, shutil
import re, signal, struct, subprocess, tempfile, threading, zlib
from statistics import median
import sys

p=argparse.ArgumentParser()
p.add_argument('--build',required=True,type=pathlib.Path)
p.add_argument('--resources',required=True,type=pathlib.Path)
p.add_argument('--world',required=True,type=pathlib.Path)
p.add_argument('--expect-refused',action='store_true',
    help='Regression baseline: expect the old SDK clone rejection in survival')
p.add_argument('--visuals', action='store_true',
    help='Also compare restored Hypixel Hyperion with a vanilla iron sword')
p.add_argument('--lava-pack', type=pathlib.Path,
    help='Optional generated lava-as-water pack, copied into the isolated client')
p.add_argument('--dungeon-helpers', action='store_true',
    help='Test manual V packet, restored Mage Beam particles and a Blood Camp fixture')
p.add_argument('--settings', action='store_true',
    help='Exercise F8 Stella layout, controls, persistence, HUD drag and chat counters')
p.add_argument('--pet', action='store_true',help='Render the opt-in Skysoft pet with synthetic server Tab rows')
p.add_argument('--skysoft-layout', action='store_true', help='Exercise SkySoft F8 categories, drag, resize and live HUD')
p.add_argument('--copy-keyboard', action='store_true',
    help='In the disposable config only, bind Copy Chat to GLFW Left Shift')
p.add_argument('--history-limit', type=int, choices=[100,300,1000,1200],
    help='Override the chat history limit in the disposable config only')
p.add_argument('--chat-motion', action='store_true',
    help='Capture chat opening motion at its longest supported duration in scratch only')
p.add_argument('--chat-tabs', action='store_true',help='Exercise channel tabs and manual outgoing routing')
p.add_argument('--chat-search', action='store_true', help='Verify Ctrl+F filters rendered history; use with --settings')
p.add_argument('--party-roster', action='store_true', help='Verify manually selected party roster commands')
p.add_argument('--party-shortcuts', action='store_true',
    help='Verify Noamm-style party chat commands and the Party Finder Helper HUD')
p.add_argument('--m7-dragons', action='store_true',
    help='Verify simultaneous remote dragons, independent health, and removal in an M7 fixture')
p.add_argument('--gui-scale', type=int, choices=[1, 2, 3, 4], default=3,
    help='Saved Minecraft GUI scale, independent of the Odin terminal scale (3)')
p.add_argument('--custom-terminal', action='store_true',
    help='Exercise the custom grid and verify that configured inventory buttons stay hidden')
p.add_argument('--ability-overlays', action='store_true',
    help='Exercise Etherwarp and Gyro with synthetic held-item data')
p.add_argument('--tab-position', choices=['ABOVE','UNDER','RIGHT'],default='ABOVE',
    help='Disposable tab position for the chat-tabs test')
a=p.parse_args()
if sys.platform != 'linux':
    p.exit(77, 'Skipped: terminal survival requires Linux (sway, Wayland and inotify).\n')
root=pathlib.Path(tempfile.mkdtemp(prefix='terminal-survival.'))
print(root,flush=True)
env=dict(os.environ,HORIZON_LAUNCHER_NO_SELF_UPDATE='1',HORIZON_NO_AUDIO='1',
    WLR_BACKENDS='headless',WLR_RENDERER='pixman',WLR_LIBINPUT_NO_DEVICES='1')
for k,v in {'HORIZON_HOME':'home','HORIZON_LAUNCHER_HOME':'launcher',
    'XDG_DATA_HOME':'xdg-data','XDG_CONFIG_HOME':'xdg-config','XDG_CACHE_HOME':'cache',
    'XDG_STATE_HOME':'state','XDG_RUNTIME_DIR':'runtime','HORIZON_LAUNCHER_TRASH':'trash',
    'HORIZON_LAUNCHER_CLIPBOARD':'clipboard','HORIZON_LAUNCHER_DESKTOP':'desktop'}.items():
    (root/v).mkdir(mode=0o700);env[k]=str(root/v)
serverdir=root/'server';serverdir.mkdir()
clientdir=root/'client';clientdir.mkdir()
options='tutorialStep:none\n'
if a.lava_pack:
    (clientdir/'resourcepacks').mkdir()
    shutil.copy2(a.lava_pack,clientdir/'resourcepacks'/a.lava_pack.name)
    options+='resourcePacks:'+json.dumps(['vanilla','file/'+a.lava_pack.name])+'\n'
(clientdir/'options.txt').write_text(options)
(serverdir/'.local/horizon-client').mkdir(parents=True)
(serverdir/'.local/horizon-client/26.3').symlink_to(a.resources.resolve(),target_is_directory=True)
shutil.copytree(a.world,serverdir/'TerminalFixture')
(serverdir/'eula.txt').write_text('eula=true\n')
(serverdir/'server.properties').write_text(
    'server-ip=127.0.0.1\nserver-port=28539\nonline-mode=false\nwhite-list=false\n'
    'enforce-whitelist=false\nforce-gamemode=true\ngamemode=survival\n'
    f'level-name=TerminalFixture\nview-distance={5 if a.ability_overlays else 2}\n'
    'simulation-distance=2\nspawn-protection=0\n')
(clientdir/'horizon-mods.txt').write_text('mod.skyblock_core:true\n')
if a.custom_terminal:
    configdir=clientdir/'horizon-mod-data/skyblock_core/skyblock_core'
    configdir.mkdir(parents=True,exist_ok=True)
    (configdir/'inventory_buttons.json').write_text(json.dumps({
        'enabled':True, 'buttons':[{'x':-28,'y':20,'icon':'minecraft:gold_ingot',
        'command':'terminal-fixture-button','requiredKey':-1}]}))
if a.pet or a.skysoft_layout or a.copy_keyboard or a.history_limit or a.chat_motion or a.chat_tabs:
    configdir=clientdir/'horizon-mod-data/skyblock_core/skyblock_core'
    configdir.mkdir(parents=True,exist_ok=True)
    config=json.loads((pathlib.Path(__file__).resolve().parents[1]/'data/skyblock_core/skysoft_hud.json').read_text())
    config['enabled']=a.skysoft_layout
    config['petEnabled']=a.skysoft_layout  # Other tests use the independent F8 gate.
    (configdir/'skysoft_hud.json').write_text(json.dumps(config))
    if a.copy_keyboard:
        config['chat']['copyChat']['settings']['key']=340
    if a.chat_motion:
        config['chat']['smoothChat']['settings']['chatOpenAnimationDuration']=700
        config['chat']['smoothChat']['settings']['messageAnimationDuration']=300
    if a.chat_tabs:
        config['chat']['tabs']['settings']['position']=a.tab_position
    (configdir/'skysoft_hud.json').write_text(json.dumps(config))
    if a.pet or a.skysoft_layout or a.history_limit:
        main=json.loads((pathlib.Path(__file__).resolve().parents[1]/'data/skyblock_core/config.json').read_text(encoding='utf-8'))
        if a.pet:
            main['skysoft_pet']['enabled']=True
        if a.skysoft_layout:
            main['skysoft_layout']={key:{'x':200,'y':100,'scale':1} for key in
                ('hotbar','armor','health','mana','experience','speed','selected_item','pet','health_text')}
            main['future_layout_test']={'preserve':42}
        if a.history_limit:
            main['chat_tools']['history_limit']=a.history_limit
        (configdir/'config.json').write_text(json.dumps(main))
if a.custom_terminal:
    cfg=configdir/'config.json'
    main=json.loads((cfg if cfg.exists() else pathlib.Path(__file__).resolve().parents[1]
        /'data/skyblock_core/config.json').read_text(encoding='utf-8'))
    main['terminals']['render_type']='CUSTOM_GUI'
    main['terminals']['scale']=2
    main['terminals']['slot_gap']=2
    main['terminals']['maximize']=False
    main['inventory_buttons']['enabled']=True
    cfg.write_text(json.dumps(main))
if a.party_roster:
    configdir=clientdir/'horizon-mod-data/skyblock_core/skyblock_core'
    configdir.mkdir(parents=True,exist_ok=True)
    cfg=configdir/'config.json'
    main=json.loads((cfg if cfg.exists() else pathlib.Path(__file__).resolve().parents[1]
        /'data/skyblock_core/config.json').read_text(encoding='utf-8'))
    main['party_helper']['display_lootshare']=True
    main['economy']['item_list']=False
    cfg.write_text(json.dumps(main))
if a.party_shortcuts:
    configdir=clientdir/'horizon-mod-data/skyblock_core/skyblock_core'
    configdir.mkdir(parents=True,exist_ok=True)
    cfg=configdir/'config.json'
    main=json.loads((cfg if cfg.exists() else pathlib.Path(__file__).resolve().parents[1]
        /'data/skyblock_core/config.json').read_text(encoding='utf-8'))
    main['party_finder'].update(stats_display=False,send_kick_line=False)
    cfg.write_text(json.dumps(main))
if a.settings or a.pet or a.skysoft_layout or a.party_shortcuts:
    # Pinned horizon-ctl cannot synthesize F7..F10. Test the registered F8 action
    # through its normal user-rebinding path, in this disposable instance only.
    with (clientdir/'horizon-mods.txt').open('a') as keys:
        keys.write('key.skyblock_core.settings:key.keyboard.f6\n')
(root/'sway.conf').write_text('output HEADLESS-1 resolution 1600x1000\nseat seat0 fallback true\n')
processes=[];logs=[]
def start(cmd,cwd,marker=None):
    log=(root/('process-'+str(len(processes))+'.log')).open('w');logs.append(log)
    proc=subprocess.Popen(cmd,cwd=cwd,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,text=True,bufsize=1,start_new_session=True)
    processes.append(proc);ready=threading.Event()
    def relay():
        for line in proc.stdout:
            log.write(line);log.flush()
            if marker and marker in line:ready.set()
        ready.set()
    threading.Thread(target=relay,daemon=True).start()
    if marker and not ready.wait(75):raise RuntimeError('No readiness: '+str(cmd))
    if marker and proc.poll() is not None:raise RuntimeError('Process exited: '+str(cmd))
    return proc
def vi(n):
    out=bytearray()
    while n>127:out.append((n&127)|128);n>>=7
    return bytes(out)+bytes([n])
def rv(data,pos=0):
    n=0
    for i in range(5):
        b=data[pos+i];n|=(b&127)<<(7*i)
        if b<128:return n,pos+i+1
    raise ValueError('varint')
def nbt(s):
    b=s.encode();return b'\x08'+struct.pack('>H',len(b))+b
def nbt_named(kind,name,payload):
    n=name.encode();return bytes([kind])+struct.pack('>H',len(n))+n+payload
def nbt_s(name,s):
    b=s.encode();return nbt_named(8,name,struct.pack('>H',len(b))+b)
def nbt_b(name,v):
    return nbt_named(1,name,bytes([1 if v else 0]))
def compound_payload(fields):
    return b''.join(fields)+b'\0'
def nbt_compound(name,fields):
    return nbt_named(10,name,compound_payload(fields))
def nbt_list(name,element_type,payloads):
    return nbt_named(9,name,bytes([element_type])+struct.pack('>i',len(payloads))+b''.join(payloads))
def root_compound(fields):
    return b'\x0a'+compound_payload(fields)
def styled_component(text,color,command,insertion='styled-insert'):
    fields=[nbt_s('text',text),nbt_s('color',color),nbt_s('insertion',insertion),
        nbt_compound('click_event',[nbt_s('action','run_command'),
            nbt_s('command',command)]),
        nbt_compound('hover_event',[nbt_s('action','show_text'),
            nbt_compound('value',[nbt_s('text','hover retains')])]),
        nbt_list('extra',10,[compound_payload([nbt_s('text',' tail'),
            nbt_s('color','aqua'),nbt_b('bold',True)])])]
    return root_compound(fields)
def component_plain(component):
    if isinstance(component,str):return component
    if isinstance(component,list):return ''.join(component_plain(x) for x in component)
    if isinstance(component,dict):
        out=component['text'] if isinstance(component.get('text'),str) else ''
        if isinstance(component.get('extra'),list):
            out+=''.join(component_plain(x) for x in component['extra'])
        return out
    return ''
def component_dicts(component):
    if isinstance(component,dict):
        yield component
        for value in component.values():yield from component_dicts(value)
    elif isinstance(component,list):
        for value in component:yield from component_dicts(value)
TIMESTAMP=re.compile(r'^\[\d{2}:\d{2}\] ')
def untimestamped(text):return TIMESTAMP.sub('',text,count=1)
def assert_timestamped(component):
    nodes=list(component_dicts(component))
    assert TIMESTAMP.match(component_plain(component)),component
    assert sum(n.get('color')=='dark_gray'
        and isinstance(n.get('text'),str) and bool(TIMESTAMP.match(n['text']))
        for n in nodes)==1,component
def event_field(node,name,legacy):
    return node.get(name) or node.get(legacy) or {}
class Proxy:
    def __init__(self):
        self.ready=threading.Event();self.writer=None;self.capture=False;self.clicks=[]
        self.abilities=[]
        self.chat_inputs=[];self.capture_chat_inputs=False
        self.thread=threading.Thread(target=self.run,daemon=True)
    def run(self):
        asyncio.run(self.serve())
    async def serve(self):
        self.loop=asyncio.get_running_loop()
        srv=await asyncio.start_server(self.peer,'127.0.0.1',28540)
        self.ready.set()
        async with srv:await srv.serve_forever()
    async def frame(self,reader):
        prefix=bytearray()
        while True:
            b=await reader.readexactly(1);prefix+=b
            if b[0]<128:break
        n,_=rv(prefix)
        return bytes(prefix),await reader.readexactly(n)
    async def peer(self,cr,cw):
        sr,sw=await asyncio.open_connection('127.0.0.1',28539)
        is_play=False
        async def transfer(r,w,inspect=False):
            nonlocal is_play
            first=True
            try:
                while True:
                    prefix,data=await self.frame(r)
                    if inspect and first:
                        ident,pos=rv(data)
                        if ident==0:
                            protocol,pos=rv(data,pos);length,pos=rv(data,pos)
                            target,pos=rv(data,pos+length+2)
                            if target==2:is_play=True;self.writer=cw
                        first=False
                    if inspect and is_play and self.capture:
                        size,pos=rv(data)
                        decoded=zlib.decompress(data[pos:]) if size else data[pos:]
                        ident,pos=rv(decoded)
                        if self.capture_chat_inputs and ident in (7,8,9):
                            length,pos=rv(decoded,pos)
                            self.chat_inputs.append(('chat' if ident==9 else 'command',
                                decoded[pos:pos+length].decode()))
                            # The fixture has no Hypixel social commands. Capture
                            # only the explicit test inputs, inject their replies.
                            continue
                        if ident==18:
                            container,pos=rv(decoded,pos);state,pos=rv(decoded,pos)
                            slot=struct.unpack_from('>h',decoded,pos)[0];pos+=2
                            button=struct.unpack_from('>b',decoded,pos)[0];pos+=1
                            kind,pos=rv(decoded,pos)
                            self.clicks.append(dict(container=container,slot=slot,button=button,kind=kind))
                        if ident==41 and a.dungeon_helpers:
                            action,pos=rv(decoded,pos)
                            if action==4:
                                position=struct.unpack_from('>q',decoded,pos)[0];pos+=8
                                direction=decoded[pos]
                                self.abilities.append(dict(action=action,position=position,direction=direction))
                                # This is a vanilla fixture, not Hypixel. Capture the
                                # class intent but never actually drop its inventory.
                                continue
                    w.write(prefix+data);await w.drain()
            except (asyncio.IncompleteReadError,ConnectionError):w.close()
        await asyncio.gather(transfer(cr,sw,True),transfer(sr,cw))
    def header(self, area='Catacombs'):
        self.inject(vi(125)+nbt('SKYBLOCK\nArea: '+area)+nbt(''))
    def inject(self, packet):
        async def send():
            data=vi(0)+packet
            self.writer.write(vi(len(data))+data);await self.writer.drain()
        asyncio.run_coroutine_threadsafe(send(),self.loop).result(10)
    def chat(self, text):
        self.inject(vi(124)+nbt(text)+b'\0')
    def chat_component(self, component):
        self.inject(vi(124)+component+b'\0')
    def ping(self, ident=1):
        self.inject(vi(62)+struct.pack('>i',ident))
    def dragon(self, ident, position):
        registry=json.loads((a.resources/'registries.json').read_text())
        kind=registry['minecraft:entity_type']['entries']['minecraft:ender_dragon']['protocol_id']
        self.inject(vi(1)+vi(ident)+ident.to_bytes(16,'big')+vi(kind)
            +struct.pack('>3d',*position)+b'\0\0\0\0\0')
    def dragon_health(self, ident, hp):
        self.inject(vi(101)+vi(ident)+bytes([9,3])+struct.pack('>f',hp)+b'\xff')
    def move_dragon(self, ident, position):
        self.inject(vi(35)+vi(ident)+vi(0)+struct.pack('>3d2f?',*position,0,0,False))
    def remove_entity(self, ident):
        self.inject(vi(78)+vi(1)+vi(ident))
    def pet_rows(self,rows):
        packet=vi(71)+bytes([1|8|32|64])+vi(len(rows))
        for i,text in enumerate(rows):
            name=f'PetFixture{i}'.encode()
            packet+=(9000+i).to_bytes(16,'big')+vi(len(name))+name+vi(0)
            packet+=b'\1\1'+nbt(text)+vi(100-i)
        self.inject(packet)
proxy=Proxy()
def ctl(*args):
    r=subprocess.run([str(a.build/'horizon-ctl'),'--socket',str(root/'client.sock'),*args],
        cwd=clientdir,env=env,capture_output=True,text=True,timeout=100)
    if r.returncode:raise RuntimeError((args,r.stdout,r.stderr))
    return json.loads(r.stdout)
def console(*commands):
    server.stdin.write('\n'.join(commands)+'\n');server.stdin.flush()
try:
    server=start([str(a.build/'horizon-client'),'--dedicated','--nogui',
        '--world','TerminalFixture'],serverdir,'Done (')
    console('whitelist off','whitelist add TerminalTester')
    proxy.thread.start();assert proxy.ready.wait(10)
    libc=ctypes.CDLL(None);fd=libc.inotify_init1(os.O_CLOEXEC)
    libc.inotify_add_watch(fd,str(root/'runtime').encode(),0x100)
    start(['sway','--config',str(root/'sway.conf')],root)
    while True:
        if not select.select([fd],[],[],20)[0]:raise RuntimeError('No compositor socket')
        os.read(fd,65536)
        sockets=[x for x in (root/'runtime').glob('wayland-*') if x.is_socket()]
        if sockets:env['WAYLAND_DISPLAY']=sockets[0].name;break
    os.close(fd)
    ctl('launch','--game',str(a.build/'horizon-client'),'--server','127.0.0.1:28540',
        '--name','TerminalTester','--control','--resources',str(a.resources),
        '--game-dir',str(clientdir),'--width','1280','--height','800','--render-distance',
        '5' if a.ability_overlays else '2','--wait')
    ctl('options-set','guiScale',str(a.gui_scale))
    proxy.capture=True;proxy.header()
    console('tp TerminalTester 0 81 0','say terminal-tp')
    ctl('wait-for','chat','terminal-tp','--timeout','15');ctl('wait','40')
    console('fill -3 81 -3 3 85 3 minecraft:air','fill -3 80 -3 3 80 3 minecraft:stone',
        'setblock 0 81 2 minecraft:air',
        'setblock 0 81 2 minecraft:chest{CustomName:{text:"Click in order!"},Items:[{Slot:11b,id:"minecraft:red_stained_glass_pane",count:1},{Slot:12b,id:"minecraft:red_stained_glass_pane",count:2}]}',
        'tp TerminalTester 0 81 0','gamemode survival TerminalTester','say terminal-ready')
    ctl('wait-for','chat','terminal-ready','--timeout','15');ctl('wait','20')
    assert ctl('state')['gamemode']=='survival'
    if a.ability_overlays:
        from PIL import Image
        console('tp TerminalTester 0.5 81 0.5 0 0',
            'setblock 0 82 12 minecraft:stone','say overlay-ready')
        ctl('wait-for','chat','overlay-ready','--timeout','15')
        ctl('look','0','0')
        ctl('screenshot',str(root/'ability-empty.png'))
        console('item replace entity TerminalTester weapon.mainhand with minecraft:diamond_shovel[minecraft:custom_data={id:"ETHERWARP_CONDUIT"}]',
            'say etherwarp-ready')
        ctl('wait-for','chat','etherwarp-ready','--timeout','15');ctl('wait','6')
        ctl('screenshot',str(root/'etherwarp.png'))
        console('setblock 0 83 12 minecraft:stone','say etherwarp-blocked')
        ctl('wait-for','chat','etherwarp-blocked','--timeout','15');ctl('wait','6')
        ctl('screenshot',str(root/'etherwarp-blocked.png'))
        console('setblock 0 83 12 minecraft:air','setblock 0 82 12 minecraft:air',
            'setblock 0 82 62 minecraft:stone','say etherwarp-far')
        ctl('wait-for','chat','etherwarp-far','--timeout','15');ctl('wait','12')
        ctl('screenshot',str(root/'etherwarp-far.png'))
        console('setblock 0 82 62 minecraft:air','setblock 0 82 12 minecraft:stone')
        console('item replace entity TerminalTester weapon.mainhand with minecraft:blaze_rod[minecraft:custom_data={id:"GYROKINETIC_WAND"}]',
            'say gyro-ready')
        ctl('wait-for','chat','gyro-ready','--timeout','15');ctl('wait','6')
        ctl('screenshot',str(root/'gyro.png'))
        def image(name):
            return Image.open(root/f'{name}.png').convert('RGB')
        baseline=image('ability-empty')
        w,h=baseline.size
        center=(w//2+6,h//2+6)
        red,green,blue=image('etherwarp').getpixel(center)
        assert blue>red+60 and green>red+25,(red,green,blue)
        red,green,blue=image('etherwarp-blocked').getpixel(center)
        assert red>max(green,blue)+60,(red,green,blue)
        far=image('etherwarp-far').crop((w//2-12,h//2-12,w//2+12,h//2+12))
        assert sum(r>max(g,b)+60 for r,g,b in far.getdata())>=12,'distant target was not red'
        def purple(im):
            return sum(b>g+25 and r>g+25
                for r,g,b in im.crop((w//4,h//4,w*3//4,h*2//3)).getdata())
        assert purple(image('gyro'))>purple(baseline)+25
        console('setblock 0 82 12 minecraft:air','item replace entity TerminalTester weapon.mainhand with minecraft:air',
            'tp TerminalTester 0 81 0','say overlay-done')
        ctl('wait-for','chat','overlay-done','--timeout','15')
    if a.visuals:
        console(
            'setblock 0 81 2 minecraft:air',
            'setblock 0 81 2 minecraft:chest{CustomName:{text:"Visual fixture"},Items:[{Slot:10b,id:"minecraft:iron_sword",count:1},{Slot:12b,id:"minecraft:diamond_sword",count:1,components:{"minecraft:item_model":"hypixel_skyblock:item/hyperion","minecraft:custom_data":{id:"HYPERION"}}}]}',
            'say visual-ready')
        ctl('wait-for','chat','visual-ready','--timeout','15');ctl('wait','10')
        ctl('interact','0','81','2');ctl('wait','20')
        from PIL import Image, ImageChops
        image_path=root/'detexturify.png'
        ctl('screenshot',str(image_path))
        w,h=ctl('status')['renderer']['size']
        scale=min(a.gui_scale,max(1,min(w//320,h//240)))
        gw,gh=math.ceil(w/scale),math.ceil(h/scale)
        ox,oy=(gw-176)//2,(gh-168)//2
        image=Image.open(image_path).convert('RGB')
        def icon(col):
            x,y=(ox+8+col*18)*scale,(oy+18+18)*scale
            return image.crop((x,y,x+16*scale,y+16*scale))
        left,right=icon(1),icon(3)
        assert ImageChops.difference(left,right).getbbox() is None, 'Hypixel model was not restored'
        # Ensure comparison did not accidentally target two empty background slots.
        assert ImageChops.difference(left, icon(2)).getbbox() is not None, 'Empty icon crop'
        print('Detexturify: Hypixel Hyperion pixels equal vanilla iron sword',flush=True)
        ctl('close');ctl('wait','5')
        particles_before=ctl('status')['particles']
        console(
            'particle minecraft:block{block_state:{Name:"minecraft:wheat",Properties:{age:"7"}}} 0 82 0 0 0 0 0 20 force TerminalTester',
            'particle minecraft:item{item:{id:"minecraft:carrot",count:1}} 0 82 0 0 0 0 0 20 force TerminalTester',
            'particle minecraft:item{item:{id:"minecraft:stone",count:1}} 0 82 0 0 0 0 0 20 force TerminalTester',
            'particle minecraft:crit 0 82 0 0 0 0 0 20 force TerminalTester',
            'say particles-done')
        ctl('wait-for','chat','particles-done','--timeout','15');ctl('wait','10')
        particles_after=ctl('status')['particles']
        print(json.dumps({'particle_counts_before':particles_before,'after':particles_after}),flush=True)
        assert particles_after.get('crit',0)-particles_before.get('crit',0)>=20, 'Control particles were not sent'
        for kind in ('block','item'):
            assert particles_after.get(kind,0)==particles_before.get(kind,0), (kind,particles_before,particles_after)
        console(
            'setblock 0 81 2 minecraft:air',
            'setblock 0 81 2 minecraft:chest{CustomName:{text:"Click in order!"},Items:[{Slot:11b,id:"minecraft:red_stained_glass_pane",count:1},{Slot:12b,id:"minecraft:red_stained_glass_pane",count:2}]}',
            'say terminal-restored')
        ctl('wait-for','chat','terminal-restored','--timeout','15');ctl('wait','10')
    if a.custom_terminal:
        console('setblock -2 81 2 minecraft:chest','say button-fixture-ready')
        ctl('wait-for','chat','button-fixture-ready','--timeout','15')
        ctl('interact','-2','81','2');ctl('wait','20')
        ctl('screenshot',str(root/'ordinary-chest.png'))
        ctl('close')
    ctl('interact','0','81','2');ctl('wait','20')
    ctl('screenshot',str(root/'before.png'))
    assert not proxy.clicks,proxy.clicks
    status=ctl('status');w,h=status['renderer']['size']
    limit=max(1,min(w//320,h//240))
    saved_scale=min(a.gui_scale,limit)
    scale=saved_scale if a.custom_terminal else min(3,limit)
    gw,gh=math.ceil(w/scale),math.ceil(h/scale)
    sample_inset=5
    if a.custom_terminal:
        x,y=(gw-256)/2+24,(gh-100)/2+24
        step=52
        sample_inset=12
        from PIL import Image
        ox,oy=(gw-176)//2,(gh-168)//2
        point=((ox-28)*scale,(oy+21)*scale)
        ordinary=Image.open(root/'ordinary-chest.png').convert('RGB')
        custom=Image.open(root/'before.png').convert('RGB')
        button_color=((-9737365)&0xffffff).to_bytes(3,'big')
        assert ordinary.getpixel(point)==tuple(button_color),'fixture inventory button did not render'
        assert custom.getpixel(point)!=ordinary.getpixel(point),'inventory button visible in custom terminal'
        # A regular chest/inventory button at this position would issue a
        # command. Check both the old hitbox and the visible custom slots.
        proxy.chat_inputs.clear()
        proxy.capture_chat_inputs=True
        ctl('click-at',str((gw-176)//2-19),str((gh-168)//2+29));ctl('wait','2')
        assert not proxy.chat_inputs,proxy.chat_inputs
        proxy.capture_chat_inputs=False
    else:
        x=(gw-176)//2+8+2*18+8
        y=(gh-168)//2+18+18+8
        step=18
    from PIL import Image
    color=Image.open(root/'before.png').convert('RGB').getpixel(
        (int((x-sample_inset)*scale),int((y-sample_inset)*scale)))
    assert color==(85,255,85),('painted first slot must match click coordinates',color)
    # click-at converts its arguments using the saved scale, then dispatches
    # the physical pointer event. Convert from the painted terminal scale.
    def terminal_click(x,y):
        ctl('click-at',str(x*scale/saved_scale),str(y*scale/saved_scale))
    terminal_click(x+step,y);ctl('wait','2')
    assert not proxy.clicks,('wrong Numbers click sent',proxy.clicks)
    terminal_click(x,y);ctl('wait','2')
    if a.expect_refused:
        assert not proxy.clicks,proxy.clicks
    else:
        assert len(proxy.clicks)==1,proxy.clicks
        assert proxy.clicks[0]['slot']==11 and proxy.clicks[0]['button']==2 and proxy.clicks[0]['kind']==3,proxy.clicks
    print(json.dumps({'survival':True,'clicks':proxy.clicks,'no_automatic_clicks':True,
        'wrong_click_blocked':True,'expected_old_refusal':a.expect_refused,'root':str(root)},indent=2),flush=True)
    (root/'results.json').write_text(json.dumps(proxy.clicks,indent=2))
    assert f'guiScale:{a.gui_scale}' in (clientdir/'options.txt').read_text().splitlines()
    gw=math.ceil(w/saved_scale)
    if a.pet:
        from PIL import Image,ImageChops
        ctl('close')
        proxy.pet_rows(['Pet:',' No pet selected',' ',' ']);ctl('wait','10')
        ctl('screenshot',str(root/'pet-empty.png'))
        proxy.pet_rows(['Pet:',' §7[Lvl 2] §6Elephant',' §5Green Bandana',' 15/730 XP'])
        ctl('wait','120');ctl('screenshot',str(root/'pet-elephant.png'))
        empty=Image.open(root/'pet-empty.png').convert('RGB')
        pet=Image.open(root/'pet-elephant.png').convert('RGB')
        w,h=pet.size
        region=(w//2,h*3//4,w,h)
        assert ImageChops.difference(empty.crop(region),pet.crop(region)).getbbox(),'Pet did not draw'
        colors=set(pet.crop(region).getdata())
        assert (255,170,0) in colors and (85,255,255) in colors,'Pet name or XP text is missing'
        # The independent F8 pet gate applies without restarting or hiding the
        # vanilla hotbar. No need to turn on the unfinished player HUD.
        gui_scale=saved_scale
        factor=max(0.5,min(w/1920,h/1080))/gui_scale
        def toggle_pet():
            ctl('key','f6','tap');ctl('wait','60')
            ctl('click-at',str(320*factor),str(365*factor));ctl('wait','8')
            ctl('key','f6','tap');ctl('wait','10')
        toggle_pet()
        cfg=clientdir/'horizon-mod-data/skyblock_core/skyblock_core/config.json'
        assert json.loads(cfg.read_text())['skysoft_pet']['enabled'] is False
        ctl('screenshot',str(root/'pet-f8-disabled.png'))
        disabled=Image.open(root/'pet-f8-disabled.png').convert('RGB')
        assert (255,170,0) not in set(disabled.crop(region).getdata()),'Pet stayed visible after disabling'
        toggle_pet()
        assert json.loads(cfg.read_text())['skysoft_pet']['enabled'] is True
        # A visible skin marker is not a skin id. Resolve it only from the
        # server's explicitly selected pet in the Pets menu, never another pet.
        proxy.pet_rows(['Pet:',' §7[Lvl 2] §6Elephant §a✦',' §5Green Bandana',' 15/730 XP'])
        ctl('wait','10');ctl('screenshot',str(root/'pet-skin-unresolved.png'))
        public=json.loads((pathlib.Path(__file__).resolve().parents[1]/'data/skyblock_core/skysoft_pet_visuals.json').read_text())
        model=public['items']['PET_SKIN_ELEPHANT_COSMIC']
        components=dict(model['components'])
        components['minecraft:custom_name']={'text':'§7[Lvl 2] §6Elephant §a✦'}
        components['minecraft:lore']=[{'text':'§eClick to despawn!'}]
        components['minecraft:custom_data']={'id':'PET','petInfo':json.dumps({
            'type':'ELEPHANT','tier':'LEGENDARY','exp':675.0,
            'skin':'ELEPHANT_COSMIC','heldItem':'GREEN_BANDANA',
            'uuid':'00000000-0000-0000-0000-000000000123'})}
        item='{Slot:10b,id:'+json.dumps(model['id'])+',count:1,components:'+json.dumps(components,ensure_ascii=False)+'}'
        chest='{CustomName:{text:"Pets"},Items:['+item+']}'
        console('setblock 0 81 2 minecraft:air','setblock 0 81 2 minecraft:chest'+chest,'say pet-skin-ready')
        ctl('wait-for','chat','pet-skin-ready','--timeout','15')
        ctl('interact','0','81','2');ctl('wait','20');ctl('close');ctl('wait','60')
        ctl('screenshot',str(root/'pet-skin-resolved.png'))
        unresolved=Image.open(root/'pet-skin-unresolved.png').convert('RGB')
        resolved=Image.open(root/'pet-skin-resolved.png').convert('RGB')
        assert ImageChops.difference(unresolved.crop(region),resolved.crop(region)).getbbox(),'Skin resolution did not change HUD'
        proxy.chat('§cAutopet §eequipped your §7[Lvl 2] §6Tiger§e! §a§lVIEW RULE')
        ctl('wait','5');ctl('screenshot',str(root/'pet-autopet-pending.png'))
        proxy.pet_rows(['Pet:',' §7[Lvl 2] §6Tiger',' §5Green Bandana',' 15/730 XP'])
        ctl('wait','15');ctl('screenshot',str(root/'pet-tiger.png'))
        proxy.pet_rows(['Pet:',' No pet selected',' ',' '])
        ctl('wait','120');ctl('screenshot',str(root/'pet-removed.png'))
        print(json.dumps({'pet_test':True,'screenshots':str(root),'no_pet_clicks':len(proxy.clicks)==1}),flush=True)
    if a.skysoft_layout:
        from PIL import Image,ImageChops
        ctl('close')
        proxy.pet_rows(['Pet:',' §7[Lvl 2] §6Elephant',' §5Green Bandana',' 15/730 XP'])
        console('give @a minecraft:diamond_sword','experience add @a 5 levels')
        ctl('wait','60')
        ctl('screenshot',str(root/'skysoft-layout-before.png'))
        ctl('key','f6','tap');ctl('wait','60')
        w,h=ctl('status')['renderer']['size']
        gui_scale=saved_scale
        factor=max(0.5,min(w/1920,h/1080))/gui_scale
        gw,gh=math.ceil(w/gui_scale),math.ceil(h/gui_scale)
        logical_w=gw/factor
        # New categories are reached with Shift+wheel, including on narrow GUI scales.
        ctl('key','shift','down');ctl('scroll-at','200','100','-100')
        ctl('key','shift','up');ctl('wait','10')
        ctl('screenshot',str(root/'skysoft-layout-categories.png'))
        offset=max(0,9*260+20-logical_w)
        config_path=clientdir/'horizon-mod-data/skyblock_core/skyblock_core/config.json'
        targets={'hotbar':(80,270),'armor':(480,170),'selected_item':(30,220),
            'health':(240,150),'mana':(350,180),'experience':(310,220),
            'speed':(420,270),'pet':(360,80),'health_text':(235,130)}
        for panel,keys in [(6,('hotbar','armor','selected_item')),(7,('health','mana','experience','speed','pet','health_text'))]:
            x=(20+panel*260-offset+60)*factor
            for index,key in enumerate(keys):
                header=(165+index*50)*factor
                ctl('click-at',str(x),str(header));ctl('wait','5')
                ctl('click-at',str(x),str(header+50*factor));ctl('wait','5')
                dest=targets[key]
                ctl('drag-at','205','105',str(dest[0]+5),str(dest[1]+5));ctl('wait','8')
                saved=json.loads(config_path.read_text())
                actual=saved['skysoft_layout'][key]
                assert abs(actual['x']-dest[0])<1 and abs(actual['y']-dest[1])<1,(key,actual,dest)
                ctl('scroll-at',str(dest[0]+5),str(dest[1]+5),'1');ctl('wait','8')
                assert abs(json.loads(config_path.read_text())['skysoft_layout'][key]['scale']-1.1)<0.001,key
                ctl('screenshot',str(root/f'skysoft-layout-editor-{key}.png'))
                ctl('key','escape','tap');ctl('wait','5')
                ctl('click-at',str(x),str(header));ctl('wait','5') # collapse
        saved=json.loads(config_path.read_text())
        assert saved['future_layout_test']=={'preserve':42}
        ctl('key','f6','tap');ctl('wait','20')
        # Server stats still feed HP/mana, but the duplicate action bar vanishes.
        stats='1,234/5,000❤   1,000❈ Defense   300/900✎ Mana   100♨ Vitality'
        proxy.inject(vi(124)+root_compound([nbt_s('text',stats),nbt_s('color','#12fe34')])+b'\1')
        ctl('wait','8')
        ctl('screenshot',str(root/'skysoft-layout-after.png'))
        before=Image.open(root/'skysoft-layout-before.png').convert('RGB')
        after=Image.open(root/'skysoft-layout-after.png').convert('RGB')
        assert (18,254,52) not in set(after.getdata()),'Original SkyBlock stat text remains'
        assert ImageChops.difference(before,after).getbbox(),'HUD did not move'
        def hud_crop(image,rect):
            return image.crop(tuple(round(n*gui_scale) for n in rect))
        hotbar=hud_crop(after,(80,270,263,295))
        assert (85,255,255) in set(hotbar.getdata()),'Real selected-slot border did not follow hotbar editor'
        assert (85,255,255) not in set(hud_crop(after,(200,100,260,125)).getdata()),'Hotbar stayed at its previous position'
        proxy.inject(vi(124)+root_compound([nbt_s('text',stats+'   ACTION_FIXTURE'),nbt_s('color','#12fe34')])+b'\1')
        ctl('wait','8');ctl('screenshot',str(root/'skysoft-actionbar-useful.png'))
        useful=Image.open(root/'skysoft-actionbar-useful.png').convert('RGB')
        assert (18,254,52) in set(useful.getdata()),'Useful action bar was removed with stats'
        proxy.inject(vi(124)+nbt('')+b'\1')
        # Regeneration must not bounce individual hearts. Inspect the real red
        # sprite pixels, not just the saved option or the editor rectangle.
        console('effect give @a minecraft:regeneration 120 0 true')
        ctl('wait','10')
        def heart_tops(prefix,frame):
            ctl('wait','3')
            path=root/f'skysoft-hearts-{prefix}-{frame}.png'
            ctl('screenshot',str(path))
            image=Image.open(path).convert('RGB')
            tops=[]
            for heart in range(10):
                x=round((240+(heart*8+4)*1.1)*gui_scale)
                red=[y for y in range(round(148*gui_scale),round(162*gui_scale))
                    if (lambda rgb:rgb[0]>180 and rgb[1]<90 and rgb[2]<90)(image.getpixel((x,y)))]
                assert red,('Missing heart sprite',heart,frame)
                tops.append(min(red))
            return tops
        for frame in range(8):
            tops=heart_tops('steady',frame)
            assert len(set(tops))==1,('Regeneration still bobs hearts',frame,tops)
        def toggle_steady():
            ctl('key','f6','tap');ctl('wait','10')
            ctl('click-at',str((20+7*260-offset+60)*factor),str(465*factor))
            ctl('wait','5');ctl('key','f6','tap');ctl('wait','5')
        toggle_steady()
        assert json.loads(config_path.read_text())['skysoft_hearts']['stop_bobbing'] is False
        assert any(len(set(heart_tops('vanilla',frame)))>1 for frame in range(16)), \
            'Regeneration baseline did not bob with the feature disabled'
        toggle_steady()
        assert json.loads(config_path.read_text())['skysoft_hearts']['stop_bobbing'] is True
        for frame in range(4):
            assert len(set(heart_tops('restored',frame)))==1
        # Reopening must preserve the same on-disk positions, without a restart.
        ctl('key','f6','tap');ctl('wait','10')
        assert json.loads(config_path.read_text())['skysoft_layout']==saved['skysoft_layout']
        ctl('key','shift','down');ctl('scroll-at','200','100','100')
        ctl('key','shift','up');ctl('wait','5')
        ctl('key','f6','tap');ctl('wait','5')
        print(json.dumps({'skysoft_layout':True,'all_nine_elements':True,
            'drag_resize_persistence':True,'unknown_fields_preserved':True,
            'server_stats_hidden':True,'useful_actionbar_kept':True,
            'steady_hearts_live_toggle':True,'root':str(root)}),flush=True)
    if a.settings:
        ctl('close');ctl('key','f6','tap');ctl('wait','60')
        from PIL import Image
        w,h=ctl('status')['renderer']['size']
        gui_scale=saved_scale
        ui_scale=max(0.5,min(w/1920,h/1080))
        factor=ui_scale/gui_scale
        gw,gh=math.ceil(w/gui_scale),math.ceil(h/gui_scale)
        logical_w,logical_h=gw/factor,gh/factor
        config=clientdir/'horizon-mod-data/skyblock_core/skyblock_core/config.json'
        def ui_click(x,y,button=None):
            args=['click-at',str(x*factor),str(y*factor)]
            if button=='right':args+=['right']
            ctl(*args);ctl('wait','8')
        ctl('screenshot',str(root/'settings-collapsed.png'))
        image=Image.open(root/'settings-collapsed.png').convert('RGB')
        # Source: Crust category header at (20,100), purple module card.
        def pixel(x,y):return image.getpixel((round(x*ui_scale),round(y*ui_scale)))
        assert pixel(25,115)==(17,17,27),('Missing Stella category header',pixel(25,115))
        assert pixel(40,150)==(134,93,212),('Missing Stella purple card',pixel(40,150))
        # Main toggle is a left click. It must persist and alter live rendering.
        ui_click(50,165)
        saved=json.loads(config.read_text())
        assert saved['dungeon_features']['room_analysis'] is False,saved
        ui_click(50,165)
        assert json.loads(config.read_text())['dungeon_features']['room_analysis'] is True
        # Puzzle group without main gate expands on left click.
        ui_click(60,265)
        ctl('screenshot',str(root/'settings-expanded.png'))
        ui_click(210,315)
        assert json.loads(config.read_text())['puzzle_solvers']['blaze'] is False
        ui_click(210,315)
        assert json.loads(config.read_text())['puzzle_solvers']['blaze'] is True
        # Filter from the real bottom search field, not a cosmetic label.
        ui_click(logical_w/2-100,logical_h-80)
        ctl('type','Melody');ctl('wait','15')
        ui_click(60,165,'right')  # gated subcategory expands on right click, like Stella
        ctl('screenshot',str(root/'settings-search.png'))
        ui_click(210,215)
        assert json.loads(config.read_text())['terminals']['melody'] is False
        ui_click(210,215)
        # Integer fields must remain JSON integers: the live terminal loader
        # deliberately rejects 4.0 as an unsigned integer.
        ui_click(logical_w/2-100,logical_h-80)
        ctl('key','ctrl','down');ctl('key','a','tap');ctl('key','ctrl','up')
        ctl('type','Normal Scale');ctl('wait','8')
        ui_click(200,208)
        ctl('type','4');ctl('key','enter','tap');ctl('wait','8')
        normal=json.loads(config.read_text())['terminals']['normal_term_size']
        assert type(normal) is int and normal==4,normal
        ctl('drag-at',str(36*factor),str(234*factor),
            str(244*factor),str(234*factor));ctl('wait','8')
        normal=json.loads(config.read_text())['terminals']['normal_term_size']
        assert type(normal) is int and normal==6,normal
        ctl('screenshot',str(root/'settings-number.png'))
        # Open the HUD editor with the pencil, drag a map without origin jump.
        ui_click(logical_w/2+130,logical_h-80)
        ctl('screenshot',str(root/'settings-hud-editor.png'))
        # Map is the last overlapping enabled element here (after Dungeon HUD).
        ctl('drag-at','40','70','60','95','95','135')
        ctl('wait','8')
        after=json.loads(config.read_text())
        assert after['dungeon_map']['x']!=2 or after['dungeon_map']['y']!=2,after
        ctl('scroll-at','95','135','1');ctl('wait','8')
        after=json.loads(config.read_text())
        assert abs(after['dungeon_map']['scale']-1.5)<0.001,after
        ctl('screenshot',str(root/'settings-hud-moved.png'))
        ctl('key','escape','tap');ctl('wait','5')  # back to settings
        ctl('key','f6','tap');ctl('wait','5')  # closes, no game action
        ctl('key','f6','tap');ctl('wait','15')  # reopens, values survive
        assert json.loads(config.read_text())['dungeon_map']==after['dungeon_map']
        ctl('screenshot',str(root/'settings-reopened.png'))
        ctl('key','escape','tap');ctl('wait','5')
        proxy.chat('Settings duplicate regression');proxy.chat('Settings duplicate regression')
        proxy.chat('Settings duplicate regression')
        styled_event=styled_component('Settings styled duplicate','gold','/styled')
        for _ in range(3):proxy.chat_component(styled_event)
        gold=styled_component('Settings collision','gold','/gold')
        red=styled_component('Settings collision','red','/red')
        for component in (gold,red,gold,red):proxy.chat_component(component)
        ctl('wait','10')
        ctl('screenshot',str(root/'settings-chat-count.png'))
        recent=ctl('messages','100')
        raw,styled=recent['chat'],recent['styled']
        # Skysoft decorates every visible line with a dark-grey local-time
        # prefix, after compaction, so keys and dividers stay clock-free.
        for component in styled:assert_timestamped(component)
        raw=[untimestamped(line) for line in raw]
        assert sum(line=='Settings duplicate regression' for line in raw)==3,raw
        plain=[untimestamped(component_plain(c)) for c in styled]
        assert any(TIMESTAMP.match(component_plain(c)) for c in styled),styled
        duplicates=[c for c,p in zip(styled,plain) if p.startswith('Settings duplicate regression')]
        assert [untimestamped(component_plain(c)) for c in duplicates]==['Settings duplicate regression (3)'],duplicates
        duplicate_nodes=list(component_dicts(duplicates[0]))
        assert any(n.get('text')==' (3)' and n.get('color')=='gray' for n in duplicate_nodes),duplicates[0]
        styled_hits=[(c,p) for c,p in zip(styled,plain) if p.startswith('Settings styled duplicate')]
        assert len(styled_hits)==1,styled_hits
        styled_hits=[styled_hits[0][0]]
        assert untimestamped(component_plain(styled_hits[0]))=='Settings styled duplicate tail (3)',styled_hits[0]
        nodes=list(component_dicts(styled_hits[0]))
        assert any(n.get('text')=='Settings styled duplicate' and n.get('color')=='gold'
            and n.get('insertion')=='styled-insert'
            and event_field(n,'click_event','clickEvent').get('action')=='run_command'
            and event_field(n,'click_event','clickEvent').get('command')=='/styled'
            and event_field(n,'hover_event','hoverEvent').get('action')=='show_text'
            and 'hover retains' in json.dumps(n) for n in nodes),styled_hits[0]
        assert any(n.get('text')==' tail' and n.get('color')=='aqua'
            and bool(n.get('bold')) for n in nodes),styled_hits[0]
        assert any(n.get('text')==' (3)' and n.get('color')=='gray' for n in nodes),styled_hits[0]
        collisions=[c for c in styled if untimestamped(component_plain(c)).startswith('Settings collision')]
        assert len(collisions)==2,collisions
        assert all(untimestamped(component_plain(c))=='Settings collision tail (2)' for c in collisions),collisions
        for color,command in (('gold','/gold'),('red','/red')):
            matches=[c for c in collisions if any(
                n.get('text')=='Settings collision' and n.get('color')==color
                and event_field(n,'click_event','clickEvent').get('command')==command
                for n in component_dicts(c))]
            assert len(matches)==1,(color,matches)
            assert any(n.get('text')==' (2)' and n.get('color')=='gray'
                for n in component_dicts(matches[0])),matches[0]
        # Five intervening messages still merge; six reset the count, and the
        # next repeat starts again at (2) instead of (4).
        proxy.chat('Settings five probe')
        for i in range(5):proxy.chat(f'Settings filler five {i}')
        proxy.chat('Settings five probe')
        proxy.chat('Settings six probe')
        for i in range(6):proxy.chat(f'Settings filler six {i}')
        proxy.chat('Settings six probe');proxy.chat('Settings six probe');ctl('wait','10')
        recent=ctl('messages','100')
        raw=[untimestamped(line) for line in recent['chat']]
        assert sum(line=='Settings duplicate regression' for line in raw)==3,recent['chat']
        styled=recent['styled']
        for component in styled:assert_timestamped(component)
        plain=[untimestamped(component_plain(c)) for c in styled]
        five=[p for p in plain if p.startswith('Settings five probe')]
        assert five==['Settings five probe (2)'],five
        six=[p for p in plain if p.startswith('Settings six probe')]
        assert sorted(six)==['Settings six probe','Settings six probe (2)'],six
        # Divider blocks: a long divider opens a block, a second divider closes
        # it and attaches both dividers to the block message; repeating that
        # message removes the previous line together with both attached
        # dividers. A divider of only five characters is an ordinary message.
        proxy.chat('========')
        proxy.chat('Settings divider probe')
        proxy.chat('--------')
        proxy.chat('Settings divider probe')
        proxy.chat('=====')
        proxy.chat('=====')
        proxy.chat('=====')
        ctl('wait','10')
        recent=ctl('messages','100')
        styled=recent['styled']
        for component in styled:assert_timestamped(component)
        plains=[untimestamped(component_plain(c)) for c in styled]
        assert 'Settings divider probe (2)' in plains,plains
        assert '========' not in plains and '--------' not in plains,plains
        assert plains.count('===== (3)')==1,plains
        assert '=====' not in plains and '===== (2)' not in plains,plains
        # Personal key 1 is GLFW RIGHT, not left. A wrapped message must
        # copy its complete parent (including the repeat count), not one row.
        copy_text='Copy parent '+('wrapped text ' * 35)+'end'
        proxy.chat(copy_text);proxy.chat(copy_text);ctl('wait','10')
        ctl('key','t','tap');ctl('wait','5')
        subprocess.run(['wl-copy','--','copy-sentinel'],env=env,check=True)
        ctl('click-at','10',str(gh-44));ctl('wait','3')
        def clipboard():
            return subprocess.check_output(['wl-paste','--no-newline'],env=env,timeout=10).decode()
        assert clipboard()=='copy-sentinel'
        ctl('click-at','10',str(gh-44),'right');ctl('wait','5')
        if a.copy_keyboard:
            assert clipboard()=='copy-sentinel'
            ctl('key','shift','tap');ctl('wait','5')
        assert clipboard()==copy_text+' (2)',clipboard()
        ctl('screenshot',str(root/'settings-chat-copy.png'))
        # No hovered row: do not copy the last snapshot or eat unrelated clicks.
        subprocess.run(['wl-copy','--','outside-sentinel'],env=env,check=True)
        ctl('click-at',str(gw-5),'20','right');ctl('wait','3')
        if a.copy_keyboard:ctl('key','shift','tap');ctl('wait','3')
        assert clipboard()=='outside-sentinel'
        literal_clock='[12:34] literal user clock stays'
        proxy.chat(literal_clock);ctl('wait','5')
        ctl('click-at','10',str(gh-44),'right');ctl('wait','5')
        if a.copy_keyboard:ctl('key','shift','tap');ctl('wait','3')
        assert clipboard()==literal_clock,clipboard()
        ctl('key','escape','tap')
        if a.chat_search:
            proxy.chat('Quartz search fixture')
            proxy.chat('Granite unrelated fixture')
            ctl('wait','8')
            ctl('key','t','tap');ctl('type','unsent draft')
            proxy.capture_chat_inputs=True
            ctl('key','ctrl','down');ctl('key','f','tap');ctl('key','ctrl','up')
            ctl('type','qUaRtZ');ctl('wait','10')
            ctl('click-at','10',str(gh-44),'right')
            if a.copy_keyboard:ctl('key','shift','tap')
            ctl('wait','4')
            assert clipboard()=='Quartz search fixture',clipboard()
            ctl('key','enter','tap');ctl('wait','4')
            assert not proxy.chat_inputs,proxy.chat_inputs
            ctl('key','enter','tap');ctl('wait','4')
            assert proxy.chat_inputs==[('chat','unsent draft')],proxy.chat_inputs
            proxy.chat_inputs.clear()
            proxy.capture_chat_inputs=False
        if a.chat_motion:
            ctl('key','t','tap')
            ctl('screenshot',str(root/'settings-chat-open-early.png'))
            ctl('wait','20')
            ctl('screenshot',str(root/'settings-chat-open-settled.png'))
            # The input background moves down when opening, not sideways or
            # fading. Isolate its broad black strip from the world behind it.
            early=Image.open(root/'settings-chat-open-early.png').convert('RGB')
            settled=Image.open(root/'settings-chat-open-settled.png').convert('RGB')
            def input_top(image):
                # The strip is translucent; detect its broad darkening edge,
                # away from the hotbar and hand, rather than a black RGB value.
                brightness=[sum(sum(image.getpixel((x,y))) for x in range(50,450))/400
                    for y in range(image.height-46,image.height-3)]
                i=min(range(1,len(brightness)),key=lambda i:brightness[i]-brightness[i-1])
                assert brightness[i]-brightness[i-1]<-40,'Missing chat input background edge'
                return image.height-46+i
            assert input_top(early)>input_top(settled),(input_top(early),input_top(settled))
            proxy.chat('Motion arrival fixture')
            ctl('wait-for','chat','Motion arrival fixture','--timeout','10')
            ctl('screenshot',str(root/'settings-chat-arrival-early.png'))
            ctl('wait','10')
            ctl('screenshot',str(root/'settings-chat-arrival-settled.png'))
            def chat_bottom(path):
                image=Image.open(path).convert('RGB')
                bottom=(gh-40)*gui_scale
                start=max(1,int(bottom-12))
                means=[sum(sum(image.getpixel((x,y))) for x in range(50,450))/400
                    for y in range(start-1,min(image.height,int(bottom+32)))]
                i=max(range(1,len(means)),key=lambda i:means[i]-means[i-1])
                assert means[i]-means[i-1]>40,'Missing chat background bottom edge'
                return start-1+i
            arrival=chat_bottom(root/'settings-chat-arrival-early.png')
            resting=chat_bottom(root/'settings-chat-arrival-settled.png')
            assert arrival>resting,(arrival,resting)
            ctl('key','escape','tap')
        if a.history_limit:
            for i in range(a.history_limit+7):
                proxy.chat(f'History capacity probe {i:04d}')
            ctl('wait','30')
            retained=ctl('messages',str(a.history_limit+30))['styled']
            probes=[untimestamped(component_plain(c)) for c in retained
                if 'History capacity probe' in component_plain(c)]
            assert len(probes)==a.history_limit,(len(probes),a.history_limit)
            assert probes[0]==f'History capacity probe {a.history_limit+6:04d}',probes[:2]
            assert probes[-1]=='History capacity probe 0007',probes[-2:]
            ctl('key','t','tap');ctl('key','pageup','tap');ctl('wait','5')
            ctl('screenshot',str(root/'settings-chat-history.png'))
            ctl('key','escape','tap')
        if a.chat_tabs:
            ctl('key','t','tap');ctl('wait','10')
            widgets=ctl('ui')
            (root/'chat-tab-widgets.json').write_text(json.dumps(widgets,indent=2))
            for label in ('All','DM','Party'):
                assert any(n.get('label')==label for n in component_dicts(widgets)),widgets
            tabs_y=max(0,gh-240)
            def tab_rect(index):
                widths=[36,36,39]  # Font: All / DM fit the 36 px minimum; Party is 27+12.
                if a.tab_position=='RIGHT':
                    return (326,max(0,gh-220)+20*index,widths[index],18)
                return (4+sum(w+2 for w in widths[:index]),
                    tabs_y if a.tab_position=='ABOVE' else gh-38,widths[index],18)
            def tab(index):
                x,y,w,h=tab_rect(index)
                if index==1:
                    ctl('click-button','DM')  # Native registered-control route.
                else:
                    ctl('click-at',str(x+5),str(y+5))
                ctl('wait','6')
                assert_tab(index)
            def assert_tab(index):
                x,y,w,h=tab_rect(index)
                ctl('screenshot',str(root/f'settings-tab-{index}.png'))
                image=Image.open(root/f'settings-tab-{index}.png').convert('RGB')
                selected=(-14128232)&0xffffff
                assert image.getpixel((round((x+3)*gui_scale),round((y+3)*gui_scale)))==(
                    selected>>16,(selected>>8)&255,selected&255),('Tab not selected',index)
            def copy_visible(expected,skip_feedback=False):
                # Same operation reads the actual rendered line parent, not the
                # unfiltered control-socket message history.
                ctl('click-at','10',str(gh-44-(9 if skip_feedback else 0)),'right')
                if a.copy_keyboard:ctl('key','shift','tap')
                ctl('wait','4')
                assert clipboard()==expected,(clipboard(),expected)
            party=styled_component('Party > [MVP+] Tester: Party tab probe','gold','/never-run')
            for _ in range(3):proxy.chat_component(party)
            proxy.chat('From Tester: Direct tab probe')
            proxy.chat('Unrelated all tab probe');ctl('wait','10')
            tab(2)
            copy_visible('Party > [MVP+] Tester: Party tab probe tail (3)')
            proxy.chat('From Tester: Hidden incoming DM')
            proxy.chat('Party > Tester: Live party line')
            proxy.chat('Unrelated hidden live line');ctl('wait','8')
            copy_visible('Party > Tester: Live party line')
            tab(1)
            copy_visible('From Tester: Hidden incoming DM',skip_feedback=True)
            tab(0)
            proxy.chat('All channel latest line');ctl('wait','6')
            copy_visible('All channel latest line')
            kept=[untimestamped(component_plain(c)) for c in ctl('messages','100')['styled']]
            assert kept.count('Party > [MVP+] Tester: Party tab probe tail (3)')==1,kept
            assert 'From Tester: Hidden incoming DM' in kept
            # Merely selecting a tab must never send a social command.
            proxy.capture_chat_inputs=True
            ctl('key','tab','tap');ctl('key','tab','tap');ctl('key','enter','tap');ctl('wait','5')
            assert_tab(1)
            for _ in range(3):ctl('key','tab','tap')
            ctl('key','space','tap');ctl('wait','5')
            assert_tab(2)
            def submit(text):
                ctl('type',text);ctl('key','enter','tap');ctl('wait','5')
                ctl('key','t','tap');ctl('wait','5')
            assert not proxy.chat_inputs,proxy.chat_inputs
            submit('party outgoing fixture')
            assert proxy.chat_inputs==[('command','pc party outgoing fixture')],proxy.chat_inputs
            for line in ('-'*53,'You are not in a party right now.','-'*53):proxy.chat(line)
            ctl('wait','8')
            copy_visible('-'*53)
            submit('/f list')
            for line in ('-'*53,'Friends List','Friend detail routed to origin','-'*53):proxy.chat(line)
            proxy.chat('Unrelated line after response');ctl('wait','8')
            copy_visible('-'*53)  # Friend response remains visible in originating Party.
            tab(1)
            copy_visible('-'*53,skip_feedback=True)  # Same response visible in DM as well.
            submit('dm outgoing fixture')
            assert proxy.chat_inputs[-1]==('command','r dm outgoing fixture'),proxy.chat_inputs
            tab(0)
            submit('all outgoing fixture')
            assert proxy.chat_inputs[-1]==('chat','all outgoing fixture'),proxy.chat_inputs
            assert len(proxy.chat_inputs)==4,proxy.chat_inputs
            proxy.capture_chat_inputs=False
            ctl('screenshot',str(root/'settings-chat-tabs-final.png'))
            ctl('key','escape','tap')
        # All lines above (single occurrences, filler messages, compacted
        # duplicates and divider lines) passed `assert_timestamped`; the
        # compacted duplicate still keeps its event/style on the original span.
        print(json.dumps({'settings_test':True,'screenshots':str(root),
            'toggle_persistence':True,'search_interaction':True,'hud_drag_persistence':True,
            'chat_single_compacted_line':True,'chat_styles_events_preserved':True,
            'chat_five_message_window':True,'chat_divider_blocks':True,
            'chat_timestamp_all_lines':True,'chat_copy_wrapped_parent':True,
            'chat_copy_no_timestamp':True,'chat_copy_binding':'keyboard' if a.copy_keyboard else 'right',
            'chat_history_limit':a.history_limit,'chat_open_motion':a.chat_motion,'chat_search':a.chat_search,
            'chat_tabs':a.chat_tabs,'tab_position':a.tab_position}),flush=True)
    if a.party_shortcuts:
        ctl('close')
        # Feed a confirmed party just as Hypixel's system chat would.
        proxy.chat('Party Members (3)')
        proxy.chat('Party Leader: TerminalTester ●')
        proxy.chat('Party Members: FixtureOne ● FixtureTwo ●')
        ctl('wait','6')
        proxy.chat_inputs.clear()
        proxy.capture_chat_inputs=True
        proxy.chat('Party > Stranger: !k FixtureTwo')
        proxy.chat('Guild > TerminalTester: !f7')
        proxy.chat('Party > TerminalTester: !k Fixture')
        ctl('wait','6')
        assert not proxy.chat_inputs,proxy.chat_inputs
        proxy.chat('Party > [VIP] FixtureOne: !f7')
        ctl('wait','25')
        proxy.chat('Party > FixtureOne: !k FixtureTwo')
        ctl('wait','25')
        proxy.chat('Party > TerminalTester: !m 7')
        ctl('wait','25')
        proxy.chat('Party > FixtureTwo: !t5')
        ctl('wait','25')
        assert proxy.chat_inputs==[
            ('command','joininstance CATACOMBS_FLOOR_SEVEN'),
            ('command','p kick fixturetwo'),
            ('command','joininstance MASTER_CATACOMBS_FLOOR_SEVEN'),
            ('command','joininstance KUUDRA_INFERNAL'),
        ],proxy.chat_inputs
        proxy.capture_chat_inputs=False
        ctl('wait','140')
        console(
            'setblock -2 81 2 minecraft:chest{CustomName:{text:"Party Finder"},'
            'Items:[{Slot:10b,id:"minecraft:player_head",count:1,components:'
            '{"minecraft:custom_name":{text:"FixtureLeader\'s Party"}}}]}',
            'say party-finder-page-ready')
        ctl('wait-for','chat','party-finder-page-ready','--timeout','15')
        ctl('interact','-2','81','2');ctl('wait','20')
        ctl('screenshot',str(root/'party-finder-page.png'))
        pixels=set(Image.open(root/'party-finder-page.png').convert('RGB')
            .crop((w*2//3,0,w,h//2)).getdata())
        assert (255,224,102) in pixels,'Party Finder Helper missing in finder menu'
        ctl('close')
        proxy.chat('Party Finder > FixtureJoin joined the dungeon group! (Mage Level 50)')
        ctl('wait','12')
        ctl('screenshot',str(root/'party-finder-helper.png'))
        pixels=set(Image.open(root/'party-finder-helper.png').convert('RGB')
            .crop((w*2//3,0,w,h//2)).getdata())
        assert {(255,224,102),(85,255,255)} <= pixels,'Party Finder Helper title or join row missing'
        ctl('key','f6','tap');ctl('wait','60')
        factor=max(0.5,min(w/1920,h/1080))/saved_scale
        ui_width,ui_height=math.ceil(w/saved_scale)/factor,math.ceil(h/saved_scale)/factor
        cfg=clientdir/'horizon-mod-data/skyblock_core/skyblock_core/config.json'
        for label,key,target in [
                ('Move Party HUD','party_display',(34,122)),
                ('Move Finder HUD','party_finder_helper',(165,122))]:
            ctl('click-at',str((ui_width/2-100)*factor),str((ui_height-80)*factor))
            ctl('key','ctrl','down');ctl('key','a','tap');ctl('key','ctrl','up')
            ctl('type',label);ctl('wait','12')
            ctl('click-at',str(60*factor),str(165*factor),'right');ctl('wait','8')
            ctl('click-at',str(85*factor),str(207*factor));ctl('wait','8')
            editor=root/f'{key}-editor.png'
            ctl('screenshot',str(editor))
            image=Image.open(editor).convert('RGB')
            border=(100,100,120)
            # The scoped drag editor renders only the selected rectangle.
            origin=next(((x,y) for y in range(35*saved_scale,180*saved_scale)
                for x in range(w*2//3,w-32) if image.getpixel((x,y))==border
                and image.getpixel((x+30,y))==border),None)
            assert origin, f'{label} did not open its drag editor'
            start=[int(n/saved_scale)+6 for n in origin]
            ctl('drag-at',str(start[0]),str(start[1]),str(target[0]+6),str(target[1]+6))
            ctl('wait','8')
            saved=json.loads(cfg.read_text())['skysoft_layout'][key]
            assert abs(saved['x']-target[0])<=2 and abs(saved['y']-target[1])<=2,saved
            ctl('key','escape','tap');ctl('wait','8')
        ctl('key','f6','tap');ctl('wait','8')
        proxy.chat('Party Finder > FixtureMoved joined the dungeon group! (Mage Level 50)')
        ctl('wait','12');ctl('screenshot',str(root/'party-huds-moved.png'))
        moved=Image.open(root/'party-huds-moved.png').convert('RGB')
        for (x,y),color in [((34,122),(255,255,85)),((165,122),(255,224,102))]:
            crop=moved.crop(((x-3)*saved_scale,(y-2)*saved_scale,(x+130)*saved_scale,(y+15)*saved_scale))
            assert color in set(crop.getdata()),f'HUD did not move to {(x,y)}'
        print(json.dumps({'party_shortcuts':True,'party_finder_helper':True}),flush=True)
    if a.party_roster:
        ctl('close')
        # The local offline server's secure-chat toast covers the top right
        # for 10 seconds after login.
        ctl('wait','220')
        from PIL import Image
        proxy.chat('Party Members (2)')
        proxy.chat('Party Leader: TerminalTester ●')
        proxy.chat_component(root_compound([
            nbt_s('text','Party Members: '),
            nbt_list('extra',10,[
                compound_payload([nbt_s('text','[VIP] FixtureGuest '),nbt_s('color','green')]),
                compound_payload([nbt_s('text','●'),nbt_s('color','red')]),
            ]),
        ]))
        proxy.chat('TerminalTester invited PendingGuest to the party! They have 60 seconds to accept.')
        ctl('wait','8')
        ctl('screenshot',str(root/'party-hud.png'))
        bounds=(w-int(155*saved_scale),45*saved_scale,w,85*saved_scale)
        pixels=set(Image.open(root/'party-hud.png').convert('RGB').crop(bounds).getdata())
        assert (255,255,85) in pixels, 'Party Display title missing'
        # A partial /p list must not authorize any destructive action.
        proxy.chat('Party Members (2)')
        proxy.chat('Party Leader: TerminalTester ●')
        ctl('wait','6');ctl('open-inventory');ctl('wait','6')
        proxy.chat_inputs.clear()
        proxy.capture_chat_inputs=True
        ctl('click-at',str(gw-60),'104');ctl('wait','5')
        assert not proxy.chat_inputs,proxy.chat_inputs
        proxy.chat('Party Members: FixtureGuest ●')
        proxy.chat('Party > FixtureGuest: Loot share secured!')
        ctl('wait','8');ctl('screenshot',str(root/'party-inventory.png'))
        pixels=set(Image.open(root/'party-inventory.png').convert('RGB').crop(bounds).getdata())
        assert any(abs(r-g)<=2 and r>b+20 for r,g,b in pixels),'Title missing in inventory'
        assert any(abs(g-b)<=2 and g>r+20 for r,g,b in pixels),'Lootshare mark missing in inventory'
        ctl('click-at',str(gw-60),'72');ctl('wait','5')
        ctl('screenshot',str(root/'party-member-panel.png'))
        screenshot=Image.open(root/'party-member-panel.png').convert('RGB')
        before=Image.open(root/'party-inventory.png').convert('RGB')
        panel_y=47 if saved_scale<=2 else max(0,(math.ceil(h/saved_scale)-166)//2-67)
        panel_edge=next(x for x in range(int((gw-305)*saved_scale),int((gw-190)*saved_scale))
            if screenshot.getpixel((x,panel_y*saved_scale))!=before.getpixel((x,panel_y*saved_scale)))
        panel_x=panel_edge/saved_scale
        def click(x,y):
            ctl('click-at',str(x),str(y));ctl('wait','5')
        click(panel_x+10,panel_y+18)
        assert not proxy.chat_inputs,proxy.chat_inputs
        click(panel_x+10,panel_y+18)
        assert not proxy.chat_inputs,proxy.chat_inputs
        click(panel_x+10,panel_y+18);click(panel_x+110,panel_y+18)
        assert proxy.chat_inputs==[('command','party transfer fixtureguest')],proxy.chat_inputs
        click(gw-60,72);click(panel_x+10,panel_y+29)
        assert len(proxy.chat_inputs)==1
        click(panel_x+110,panel_y+29)
        assert proxy.chat_inputs[-1]==('command','party kick fixtureguest'),proxy.chat_inputs
        click(gw-60,104)
        assert len(proxy.chat_inputs)==2
        click(gw-20,104)
        assert proxy.chat_inputs[-1]==('command','party disband'),proxy.chat_inputs
        click(gw-60,93);click(gw-20,93)
        assert proxy.chat_inputs[-1]==('command','party leave'),proxy.chat_inputs
        assert len(proxy.chat_inputs)==4,proxy.chat_inputs
        proxy.capture_chat_inputs=False
        ctl('key','escape','tap')
        print(json.dumps({'party_roster':True,'waits_for_complete_roster':True,'confirms_kick_and_disband':True}),flush=True)
    if a.dungeon_helpers:
        ctl('close')
        # A registered key must not drop anything in a dungeon before its start.
        ctl('key','v','tap');ctl('wait','3')
        assert not proxy.abilities,proxy.abilities
        proxy.chat('[NPC] Mort: Here, I found this map when I first entered the dungeon.')
        ctl('wait','5')
        console('give TerminalTester minecraft:iron_sword','say ability-item-ready')
        ctl('wait-for','chat','ability-item-ready','--timeout','15');ctl('wait','5')
        before=ctl('inventory')
        ctl('key','v','tap');ctl('wait','3')
        assert proxy.abilities==[dict(action=4,position=0,direction=0)],proxy.abilities
        after=ctl('inventory')
        assert before==after,('Inventory prediction changed',before,after)
        ctl('open-inventory');ctl('key','v','tap');ctl('wait','3')
        assert len(proxy.abilities)==1,proxy.abilities
        ctl('close');ctl('wait','3')
        assert len(proxy.abilities)==1,proxy.abilities
        ctl('key','v','down');ctl('wait','3')
        assert len(proxy.abilities)==2,proxy.abilities
        for _ in range(4):ctl('key','v','repeat')
        ctl('wait','3');ctl('key','v','up')
        assert len(proxy.abilities)==2,proxy.abilities
        before_particles=ctl('status')['particles']
        console('particle minecraft:firework 0 82 0 0 0 0 0 20 force TerminalTester',
            'particle minecraft:flame 0 82 0 0 0 0 0 20 force TerminalTester','say mage-particles-ready')
        ctl('wait-for','chat','mage-particles-ready','--timeout','15');ctl('wait','5')
        after_particles=ctl('status')['particles']
        assert after_particles.get('firework',0)-before_particles.get('firework',0)==20,(before_particles,after_particles)
        assert after_particles.get('flame',0)==before_particles.get('flame',0),(before_particles,after_particles)
        import base64
        def head(hash):
            texture=base64.b64encode(json.dumps({'textures':{'SKIN':{'url':'https://textures.minecraft.net/texture/'+hash}}}).encode()).decode()
            return '{id:"minecraft:player_head",count:1,components:{"minecraft:profile":{properties:[{name:"textures",value:"'+texture+'"}]}}}'
        watcher=head('5662b6fb4b8b586dc4cdf803b0444d9b41d245cdf668dab38fa6c064afe8e461')
        skull=head('5a79860aca799407c0faa10b1bbcf42998fad4ebcf31d7a214180826b4ac94e1')
        console(
            'summon minecraft:zombie 0 81 4 {NoAI:1b,NoGravity:1b,Silent:1b,Invulnerable:1b,Tags:["bloodwatcher"],equipment:{head:'+watcher+'}}',
            'summon minecraft:armor_stand 0 81 6 {NoGravity:1b,Invisible:1b,Invulnerable:1b,Tags:["bloodskull"],equipment:{head:'+skull+'}}',
            'say blood-spawned')
        ctl('wait-for','chat','blood-spawned','--timeout','15');ctl('wait','20')
        proxy.chat("[BOSS] The Watcher: Ah, you've finally arrived.")
        ctl('wait','3')
        console('tp @e[tag=bloodskull,limit=1] 1 81 6','say blood-first')
        ctl('wait-for','chat','blood-first','--timeout','15');ctl('wait','3')
        proxy.ping();proxy.ping()
        console('tp @e[tag=bloodskull,limit=1] 2 81 6','say blood-second')
        ctl('wait-for','chat','blood-second','--timeout','15');ctl('wait','3')
        proxy.ping();proxy.ping()
        ctl('look-at','8','83','6');ctl('wait','3')
        ctl('screenshot',str(root/'blood-helper.png'))
        # Finish the same 400-ping timer without wall-clock sleeps.
        for _ in range(396):proxy.ping()
        ctl('wait','3')
        ctl('screenshot',str(root/'blood-kill-title.png'))
        print(json.dumps({'class_ability_packets':proxy.abilities,
            'inventory_unchanged':True,'screens_do_not_queue_ability':True,
            'mage_beam_fireworks_restored':True,'flames_still_hidden':True,
            'blood_fixture':str(root/'blood-helper.png')},indent=2),flush=True)
    if a.m7_dragons:
        ctl('close')
        console('forceload add 0 48 47 111','gamemode creative TerminalTester',
            'tp TerminalTester 1 19 77 -90 0','say dragon-fixture-position')
        ctl('wait-for','chat','dragon-fixture-position','--timeout','15')
        ctl('wait','20')
        console('fill 0 10 54 46 25 78 air','fill 0 10 79 46 25 103 air',
            'fill 0 26 54 46 34 78 air','fill 0 26 79 46 34 103 air',
            'fill 0 18 73 4 18 81 stone','say dragon-fixture-ready')
        ctl('wait-for','chat','dragon-fixture-ready','--timeout','15')
        proxy.header('The Catacombs (M7)')
        ctl('wait','30')
        ctl('screenshot',str(root/'dragons-empty.png'))
        proxy.dragon(8060,(28.5,17.0,66.5))
        proxy.dragon(8080,(28.5,17.0,87.5))
        ctl('wait','12')
        ctl('screenshot',str(root/'dragons-spawn.png'))
        proxy.dragon_health(8060,900e6)
        proxy.dragon_health(8080,300e6)
        ctl('wait','16')
        ctl('screenshot',str(root/'dragons-both.png'))
        proxy.move_dragon(8080,(28.5,22.0,87.5))
        ctl('wait','12')
        ctl('screenshot',str(root/'dragons-moved.png'))
        proxy.remove_entity(8060)
        ctl('wait','12')
        ctl('screenshot',str(root/'dragons-one.png'))
        from PIL import Image
        empty,spawn,both,one,moved=(Image.open(root/f'dragons-{part}.png').convert('RGB')
            for part in ('empty','spawn','both','one','moved'))
        # Facing east, the red dragon (north) is left of the green dragon.
        left=(w//5,h*3//8,w//2,h*2//3)
        right=(w//2,h*3//8,w*5//6,h*2//3)
        # The outline pass uses several shades of each color; match hue and
        # coverage rather than requiring undimmed pixels on every frame.
        red=lambda r,g,b: r>=125 and abs(g-b)<=4 and abs(r-3*g)<=5
        green=lambda r,g,b: g>=125 and abs(r-b)<=4 and abs(g-3*r)<=5
        orange=lambda r,g,b: r>=145 and abs(2*r-3*g)<=7 and b<=3
        def color_rows(frame, area, matches):
            x1,y1,x2,_=area
            return [y1+i//(x2-x1) for i,pixel in enumerate(frame.crop(area).get_flattened_data())
                if matches(*pixel)]
        for area,outline,hp in [(left,red,green),(right,green,orange)]:
            assert len(color_rows(spawn,area,outline))>100, 'Outline is missing at spawn'
            assert len(color_rows(both,area,outline))>100, 'Outline is missing after health update'
            assert len(color_rows(both,area,hp))>100, 'Dragon health label is missing'
        for color in (red,green):
            assert len(color_rows(one,left,color))<=len(color_rows(empty,left,color))+10, 'Removed dragon still drawn'
        assert len(color_rows(one,right,orange))>100, 'Surviving dragon lost its health label'
        for color in (orange,green):
            assert median(color_rows(moved,right,color))<median(color_rows(both,right,color))-15, 'Dragon or health label did not move'
        print(json.dumps({'m7_dragons':True,'independent_health_and_removal':True}),flush=True)
    if a.lava_pack:
        ctl('close')
        console('setblock 2 80 0 minecraft:lava','say lava-ready')
        ctl('wait-for','chat','lava-ready','--timeout','15');ctl('wait','20')
        ctl('look-at','2.5','80.85','0.5')
        ctl('screenshot',str(root/'lava-water.png'))
        from PIL import Image
        image=Image.open(root/'lava-water.png').convert('RGB')
        w,h=image.size
        center=image.crop((w//2-24,h//2-24,w//2+24,h//2+24))
        blue=sum(b>r*1.3 and b>g*1.1 for r,g,b in center.get_flattened_data())
        assert blue>100,('Lava texture is not water-blue',blue)
        print('Lava remains lava on server; blue water texture rendered',flush=True)
        console('setblock 0 81 0 minecraft:fire','say fire-ready')
        ctl('wait-for','chat','fire-ready','--timeout','15');ctl('wait','20')
        console('tp TerminalTester 1 81 0','setblock 0 81 0 minecraft:air','data get entity TerminalTester Fire','say burning-ready')
        ctl('wait-for','chat','burning-ready','--timeout','15');ctl('wait','2')
        ctl('screenshot',str(root/'burning-no-overlay.png'))
finally:
    try:ctl('quit')
    except Exception:pass
    for proc in reversed(processes):
        try:os.killpg(proc.pid,signal.SIGTERM)
        except ProcessLookupError:pass
    for proc in processes:
        try:proc.wait(timeout=15)
        except subprocess.TimeoutExpired:os.killpg(proc.pid,signal.SIGKILL);proc.wait()
    for log in logs:log.close()
