// SPDX-License-Identifier: LGPL-3.0-or-later
// Dev-time adaptation of Stella 1.0.7 LuminaFont. No Minecraft assets involved.
import org.lwjgl.stb.*;
import org.lwjgl.system.MemoryUtil;
import java.awt.image.BufferedImage;
import javax.imageio.ImageIO;
import java.nio.*;
import java.nio.file.*;
import java.util.*;
import java.util.zip.ZipFile;
import com.github.weisj.jsvg.SVGDocument;
import com.github.weisj.jsvg.parser.LoaderContext;
import com.github.weisj.jsvg.parser.SVGLoader;
import com.github.weisj.jsvg.view.ViewBox;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.net.URI;

public class StellaFontAtlas {
    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.US);
        Path out = Path.of(args[1]);
        Files.createDirectories(out.resolve("assets/skyblock_core/textures/gui"));
        Files.createDirectories(out.resolve("data/skyblock_core"));
        byte[] bytes;
        try (ZipFile jar = new ZipFile(args[0])) {
            // IMPORTANT: LuminaV2.inter actually loads montserrat.ttf, not inter.ttf.
            bytes = jar.getInputStream(jar.getEntry("assets/stella/font/montserrat.ttf")).readAllBytes();
        }
        ByteBuffer data = MemoryUtil.memAlloc(bytes.length).put(bytes).flip();
        STBTTFontinfo info = STBTTFontinfo.malloc();
        if (!STBTruetype.stbtt_InitFont(info, data)) throw new IllegalStateException("Invalid font");
        int[] ascent = {0}, descent = {0}, gap = {0};
        STBTruetype.stbtt_GetFontVMetrics(info, ascent, descent, gap);
        float top = (float)(ascent[0] + gap[0]) / (ascent[0] + gap[0] - descent[0]) * 48f;
        STBTTPackedchar.Buffer chars = STBTTPackedchar.malloc(96);
        STBTTPackContext context = STBTTPackContext.malloc();
        ByteBuffer pixels = MemoryUtil.memCalloc(2048 * 2048);
        if (!STBTruetype.stbtt_PackBegin(context, pixels, 2048, 2048, 0, 3, 0L))
            throw new IllegalStateException("PackBegin failed");
        STBTruetype.stbtt_PackSetOversampling(context, 2, 2);
        if (!STBTruetype.stbtt_PackFontRange(context, data, 0, -48f, 32, chars))
            throw new IllegalStateException("Font did not fit");
        STBTruetype.stbtt_PackEnd(context);
        BufferedImage image = new BufferedImage(2048, 2048, BufferedImage.TYPE_INT_ARGB);
        for (int y=0;y<2048;y++) for (int x=0;x<2048;x++)
            image.setRGB(x,y,((pixels.get(y*2048+x)&255)<<24)|0xffffff);
        ImageIO.write(image,"png",out.resolve("assets/skyblock_core/textures/gui/stella_font.png").toFile());
        StringBuilder json = new StringBuilder("{\"bake\":48,\"atlas\":[2048,2048],\"align_top\":"+top+",\"glyphs\":[");
        try (STBTTAlignedQuad q = STBTTAlignedQuad.malloc()) {
            for (int i=0;i<96;i++) {
                float[] x={0}, y={top};
                STBTruetype.stbtt_GetPackedQuad(chars,2048,2048,i,x,y,q,false);
                if (i>0) json.append(',');
                json.append(String.format(Locale.US,"[%s,%s,%s,%s,%s,%s,%s,%s,%s]",
                    q.x0(),q.y0(),q.x1(),q.y1(),q.s0(),q.t0(),q.s1(),q.t1(),x[0]));
            }
        }
        json.append("]}\n");
        Files.writeString(out.resolve("data/skyblock_core/stella_font.json"),json);
        Files.writeString(out.resolve("assets/skyblock_core/textures/gui/stella_font.png.mcmeta"),
            "{\"texture\":{\"blur\":true,\"clamp\":true}}\n");
        info.free(); chars.free(); context.free();
        MemoryUtil.memFree(data); MemoryUtil.memFree(pixels);
        try (ZipFile jar = new ZipFile(args[0])) {
            for (String name : new String[]{"dropdown","edit_locations"}) {
                var input = jar.getInputStream(jar.getEntry("assets/stella/logos/"+name+".svg"));
                SVGDocument svg = new SVGLoader().load(input,new URI(""),LoaderContext.createDefault());
                int w=(int)(svg.size().width*4f),h=(int)(svg.size().height*4f);
                BufferedImage icon=new BufferedImage(w,h,BufferedImage.TYPE_INT_ARGB);
                Graphics2D g=icon.createGraphics();
                g.setRenderingHint(RenderingHints.KEY_ANTIALIASING,RenderingHints.VALUE_ANTIALIAS_ON);
                g.setRenderingHint(RenderingHints.KEY_STROKE_CONTROL,RenderingHints.VALUE_STROKE_PURE);
                svg.render(null,g,new ViewBox(w,h));g.dispose();
                String target=name.equals("dropdown")?"stella_caret_down":"stella_edit_locations";
                ImageIO.write(icon,"png",out.resolve("assets/skyblock_core/textures/gui/"+target+".png").toFile());
                Files.writeString(out.resolve("assets/skyblock_core/textures/gui/"+target+".png.mcmeta"),
                    "{\"texture\":{\"blur\":true,\"clamp\":true}}\n");
                if (name.equals("dropdown")) {
                    BufferedImage right=new BufferedImage(h,w,BufferedImage.TYPE_INT_ARGB);
                    for(int y=0;y<h;y++)for(int x=0;x<w;x++)right.setRGB(y,w-1-x,icon.getRGB(x,y));
                    ImageIO.write(right,"png",out.resolve("assets/skyblock_core/textures/gui/stella_caret_right.png").toFile());
                    Files.writeString(out.resolve("assets/skyblock_core/textures/gui/stella_caret_right.png.mcmeta"),
                        "{\"texture\":{\"blur\":true,\"clamp\":true}}\n");
                }
            }
        }
        System.out.println("Stella Montserrat atlas baked with original STB parameters; alignTop="+top);
    }
}
