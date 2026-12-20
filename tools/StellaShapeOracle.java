// Development-only oracle: execute the installed Stella JAR, not its Rust port.
// Classpath: Stella, its matching Minecraft client, Kotlin, JOML and dependencies.
import java.lang.reflect.*;
import java.util.*;

class StellaShapeOracle {
    public static void main(String[] args) throws Exception {
        Class<?> type=Class.forName("co.stellarskys.stella.api.luminav2.render.LuminaShapeRenderer");
        Object renderer=type.getField("INSTANCE").get(null);
        Method clamp=type.getMethod("clampRadii",float.class,float.class,float.class,float.class,float.class,float.class);
        Method outline=type.getMethod("getOutline",float.class,float.class,float.class,float.class,float[].class,float[].class);
        Method normals=type.getMethod("getNormals",List.class);
        Method mix=type.getDeclaredMethod("lerpColor",int.class,int.class,float.class);
        mix.setAccessible(true);
        float[][] cases={
            {0,0,42,22,11,11,11,11},
            {20,100,240,40,10,10,0,0},
            {1.25f,3.75f,40,20,30,30,30,30},
            {20,100,240,400,0,0,10,10},
        };
        System.out.print("{\"cases\":[");
        for(int i=0;i<cases.length;i++){
            if(i>0)System.out.print(",");
            float[] c=cases[i];
            float[] radii=(float[])clamp.invoke(renderer,c[4],c[5],c[6],c[7],c[2],c[3]);
            List<?> points=(List<?>)outline.invoke(renderer,c[0],c[1],c[2],c[3],radii,null);
            List<?> ns=(List<?>)normals.invoke(renderer,points);
            System.out.print("{\"input\":"+Arrays.toString(c)+",\"radii\":"+Arrays.toString(radii)+",\"points\":");
            vectors(points);
            System.out.print(",\"normals\":");
            vectors(ns);
            System.out.print("}");
        }
        System.out.print("],\"midpoint\":"+Integer.toUnsignedString((int)mix.invoke(renderer,0xff865dd4,0xffcba6f7,0.5f))+"}");
    }
    static void vectors(List<?> points)throws Exception{
        System.out.print("[");
        boolean comma=false;
        for(Object p:points){
            if(comma)System.out.print(",");
            comma=true;
            Class<?> type=p.getClass();
            System.out.print("["+type.getField("x").getFloat(p)+","+type.getField("y").getFloat(p)+"]");
        }
        System.out.print("]");
    }
}
