"""Remote survival regression. Isolated game/server/compositor; no credentials.

Requires a built native mod, prepared read-only resources, a disposable fixture
world containing the origin chunks, and sway for an unfocused headless display.
The supplied world is copied, never opened in place.
"""
import argparse, asyncio, ctypes, json, math, os, pathlib, select, shutil
import signal, struct, subprocess, tempfile, threading, zlib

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
a=p.parse_args()
root=pathlib.Path(tempfile.mkdtemp(prefix='terminal-survival.',dir='/tmp/opencode'))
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
if a.lava_pack:
    (clientdir/'resourcepacks').mkdir()
    shutil.copy2(a.lava_pack,clientdir/'resourcepacks'/a.lava_pack.name)
    (clientdir/'options.txt').write_text('resourcePacks:'+json.dumps(
        ['vanilla','file/'+a.lava_pack.name])+'\n')
(serverdir/'.local/horizon-client').mkdir(parents=True)
(serverdir/'.local/horizon-client/26.3').symlink_to(a.resources.resolve(),target_is_directory=True)
shutil.copytree(a.world,serverdir/'TerminalFixture')
(serverdir/'eula.txt').write_text('eula=true\n')
(serverdir/'server.properties').write_text(
    'server-ip=127.0.0.1\nserver-port=28539\nonline-mode=false\nwhite-list=false\n'
    'enforce-whitelist=false\nforce-gamemode=true\ngamemode=survival\n'
    'level-name=TerminalFixture\nview-distance=2\nsimulation-distance=2\nspawn-protection=0\n')
(clientdir/'horizon-mods.txt').write_text('mod.skyblock_core:true\n')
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
class Proxy:
    def __init__(self):
        self.ready=threading.Event();self.writer=None;self.capture=False;self.clicks=[]
        self.abilities=[]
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
    def header(self):
        async def send():
            data=vi(125)+nbt('SKYBLOCK\nArea: Catacombs')+nbt('')
            data=vi(0)+data
            self.writer.write(vi(len(data))+data);await self.writer.drain()
        asyncio.run_coroutine_threadsafe(send(),self.loop).result(10)
    def inject(self, packet):
        async def send():
            data=vi(0)+packet
            self.writer.write(vi(len(data))+data);await self.writer.drain()
        asyncio.run_coroutine_threadsafe(send(),self.loop).result(10)
    def chat(self, text):
        self.inject(vi(124)+nbt(text)+b'\0')
    def ping(self, ident=1):
        self.inject(vi(62)+struct.pack('>i',ident))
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
        '--game-dir',str(clientdir),'--width','1280','--height','800','--render-distance','2','--wait')
    # Match the saved ODIN normal scale. Options are written only in this
    # disposable client directory, never in the user's running instance.
    ctl('options-set','guiScale','3')
    proxy.capture=True;proxy.header()
    console('tp TerminalTester 0 81 0','say terminal-tp')
    ctl('wait-for','chat','terminal-tp','--timeout','15');ctl('wait','40')
    console('fill -3 81 -3 3 85 3 minecraft:air','fill -3 80 -3 3 80 3 minecraft:stone',
        'setblock 0 81 2 minecraft:air',
        'setblock 0 81 2 minecraft:chest{CustomName:{text:"Click in order!"},Items:[{Slot:11b,id:"minecraft:red_stained_glass_pane",count:1},{Slot:12b,id:"minecraft:red_stained_glass_pane",count:2}]}',
        'tp TerminalTester 0 81 0','gamemode survival TerminalTester','say terminal-ready')
    ctl('wait-for','chat','terminal-ready','--timeout','15');ctl('wait','20')
    assert ctl('state')['gamemode']=='survival'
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
        scale=min(3,max(1,min(w//320,h//240)))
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
    ctl('interact','0','81','2');ctl('wait','20')
    ctl('screenshot',str(root/'before.png'))
    assert not proxy.clicks,proxy.clicks
    status=ctl('status');w,h=status['renderer']['size']
    # Vanilla normal terminal scale 3, subject to the 320x240 minimum.
    scale=min(3,max(1,min(w//320,h//240)))
    gw,gh=math.ceil(w/scale),math.ceil(h/scale)
    x=(gw-176)//2+8+2*18+8
    y=(gh-168)//2+18+18+8
    ctl('click-at',str(x+18),str(y));ctl('wait','2')
    assert not proxy.clicks,('wrong Numbers click sent',proxy.clicks)
    ctl('click-at',str(x),str(y));ctl('wait','2')
    if a.expect_refused:
        assert not proxy.clicks,proxy.clicks
    else:
        assert len(proxy.clicks)==1,proxy.clicks
        assert proxy.clicks[0]['slot']==11 and proxy.clicks[0]['button']==2 and proxy.clicks[0]['kind']==3,proxy.clicks
    print(json.dumps({'survival':True,'clicks':proxy.clicks,'no_automatic_clicks':True,
        'wrong_click_blocked':True,'expected_old_refusal':a.expect_refused,'root':str(root)},indent=2),flush=True)
    (root/'results.json').write_text(json.dumps(proxy.clicks,indent=2))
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
