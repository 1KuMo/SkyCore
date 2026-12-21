// Development-only oracle. Run with the installed Skyblocker + fastutil JARs:
// java -cp "<skyblocker.jar>:<fastutil.jar>" tools/TicTacToeOracle.java tools/skyblocker_ttt_oracle.txt
// On Windows, separate the two classpath entries with ';' instead of ':'.
// Invokes the real installed class, not the decompiled/reimplemented solver.
import de.hysky.skyblocker.utils.tictactoe.TicTacToeUtils;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;

class TicTacToeOracle {
    static boolean won(char[][] b, char c) {
        for (int i=0;i<3;i++) {
            if (b[i][0]==c && b[i][1]==c && b[i][2]==c) return true;
            if (b[0][i]==c && b[1][i]==c && b[2][i]==c) return true;
        }
        return (b[0][0]==c && b[1][1]==c && b[2][2]==c)
            || (b[0][2]==c && b[1][1]==c && b[2][0]==c);
    }
    public static void main(String[] args) throws Exception {
        Method score = TicTacToeUtils.class.getDeclaredMethod("alphabeta",
            char[][].class, int.class, int.class, int.class, boolean.class);
        score.setAccessible(true);
        StringBuilder out = new StringBuilder("# Skyblocker 6.12.0-beta.2+26.2 installed JAR; ternary board, optimal O-move bitmask\n");
        for (int code=0;code<19683;code++) {
            char[][] b = new char[3][3];
            int n=code, xs=0, os=0;
            for (int i=0;i<9;i++,n/=3) {
                b[i/3][i%3] = n%3==1 ? 'X' : n%3==2 ? 'O' : 0;
                if (n%3==1) xs++;
                if (n%3==2) os++;
            }
            if (xs!=os+1 || won(b,'X') || won(b,'O') || xs+os==9) continue;
            int best=Integer.MIN_VALUE, mask=0;
            for (int i=0;i<9;i++) {
                if (b[i/3][i%3]!=0) continue;
                b[i/3][i%3]='O';
                int s=(int)score.invoke(null,b,Integer.MIN_VALUE,Integer.MAX_VALUE,0,false);
                b[i/3][i%3]=0;
                if (s>best) { best=s; mask=0; }
                if (s==best) mask |= 1<<i;
            }
            out.append(code).append(' ').append(mask).append('\n');
        }
        Files.writeString(Path.of(args[0]),out.toString());
    }
}
