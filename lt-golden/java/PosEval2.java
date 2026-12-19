import opennlp.tools.postag.*;
import java.io.*;

public final class PosEval2 {
  public static void main(String[] args) throws Exception {
    POSModel model = new POSModel(new FileInputStream(args[0] + "/pos-zip.bin"));
    POSTaggerFactory factory = (POSTaggerFactory) model.getFactory();
    POSContextGenerator cg = factory.getPOSContextGenerator(3);
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    String[] toks = in.readLine().split(" ");
    String[] tags = in.readLine().split(" ");  // prior decisions
    int index = Integer.parseInt(in.readLine().trim());
    String[] context = cg.getContext(index, toks, tags, null);
    System.err.println("context: " + String.join(" ", context));
    double[] probs = model.getPosModel().eval(context);
    StringBuilder sb = new StringBuilder();
    for (int i = 0; i < probs.length; i++) {
      sb.append(model.getPosModel().getOutcome(i)).append('=').append(probs[i]).append('\n');
    }
    System.out.print(sb);
  }
}
