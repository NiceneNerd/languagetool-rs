import opennlp.tools.postag.*;
import java.io.*;

/** Walk a fixed prior path: stdin lines = tokens, then the path tags, then index range. */
public final class PosEvalPath {
  public static void main(String[] args) throws Exception {
    POSModel model = new POSModel(new FileInputStream(args[0] + "/pos-zip.bin"));
    POSTaggerFactory factory = (POSTaggerFactory) model.getFactory();
    POSContextGenerator cg = factory.getPOSContextGenerator(3);
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    String[] toks = in.readLine().split(" ");
    String[] tags = in.readLine().split(" ");
    for (int index = 0; index < toks.length; index++) {
      String[] priors = java.util.Arrays.copyOf(tags, index);
      String[] context = cg.getContext(index, toks, priors, null);
      System.err.println("STEP " + index + " context: " + String.join(" ", context));
      double[] probs = model.getPosModel().eval(context);
      StringBuilder sb = new StringBuilder("STEP " + index);
      // print only the top-4 outcomes
      Integer[] order = new Integer[probs.length];
      for (int i = 0; i < order.length; i++) order[i] = i;
      java.util.Arrays.sort(order, (a, b) -> Double.compare(probs[b], probs[a]));
      for (int i = 0; i < 4 && i < order.length; i++) {
        sb.append(' ').append(model.getPosModel().getOutcome(order[i])).append('=').append(probs[order[i]]);
      }
      System.out.println(sb);
    }
  }
}
