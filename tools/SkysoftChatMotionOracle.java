// Calls the installed SkySoft class, rather than a copied easing formula.
// Compile with Skysoft-0.1.33-mc26.2.jar and kotlin-stdlib on the classpath.
import com.skysoft.features.chat.ChatMotionProfile;

public final class SkysoftChatMotionOracle {
    public static void main(String[] args) {
        for (float progress : new float[]{0f, .25f, .5f, .75f, 1f}) {
            System.out.printf(java.util.Locale.ROOT, "%s %.9f %.9f%n", progress,
                ChatMotionProfile.messageDisplacement(9, progress),
                ChatMotionProfile.inputDisplacement(500, progress));
        }
    }
}
