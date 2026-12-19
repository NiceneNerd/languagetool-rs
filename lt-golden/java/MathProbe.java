import java.io.*;
public final class MathProbe {
  public static void main(String[] args) throws Exception {
    DataInputStream in = new DataInputStream(new BufferedInputStream(System.in));
    DataOutputStream out = new DataOutputStream(new BufferedOutputStream(System.out));
    while (true) {
      double x;
      try { x = in.readDouble(); } catch (EOFException e) { break; }
      out.writeDouble(StrictMath.exp(x));
      out.writeDouble(StrictMath.log(x));
    }
    out.flush();
  }
}
