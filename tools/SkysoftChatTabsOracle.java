// Executes the installed SkySoft tab geometry and system-message predicates.
// Classpath: Skysoft-0.1.33-mc26.2.jar and its kotlin-stdlib.
import com.skysoft.config.ChatTabPosition;
import com.skysoft.features.chat.ChatTabBounds;
import com.skysoft.features.chat.ChatTabs;
import java.lang.reflect.Field;
import java.util.List;
import kotlin.text.Regex;

public final class SkysoftChatTabsOracle {
    public static void main(String[] args) throws Exception {
        for (var position : ChatTabPosition.values()) {
            for (ChatTabBounds bounds : ChatTabs.INSTANCE.layout$mc26_2(
                    position, List.of(36, 36, 43), 240, 320, 180)) {
                System.out.printf("%s %d %d %d %d%n", position.name(), bounds.getX(),
                    bounds.getY(), bounds.getWidth(), bounds.getHeight());
            }
        }
        var router = Class.forName("com.skysoft.features.chat.ChatTabMessageRouter");
        for (String pattern : List.of("partySystemPattern", "guildSystemPattern",
                "directMessageSystemPattern")) {
            Field field = router.getDeclaredField(pattern);
            field.setAccessible(true);
            Regex regex = (Regex) field.get(null);
            for (String text : List.of("You are not in a party right now.",
                    "Party Members (3)", "Guild List", "Guild > Tester joined.",
                    "You don't have anyone to reply to!", "From stash: 10 items",
                    "Unrelated all tab probe")) {
                System.out.printf("%s %s %s%n", pattern, regex.matches(text), text);
            }
        }
    }
}
