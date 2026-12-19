import opennlp.tools.postag.*;
import opennlp.tools.ml.BeamSearch;
import opennlp.tools.util.Sequence;
import opennlp.tools.util.SequenceValidator;
import opennlp.tools.ml.model.MaxentModel;
import java.io.*;
import java.util.*;

/** Exact copy of BeamSearch.bestSequences with prints. */
public final class PosBeamTrace {
  public static void main(String[] args) throws Exception {
    POSModel model = new POSModel(new FileInputStream(args[0] + "/pos-zip.bin"));
    POSTaggerFactory factory = (POSTaggerFactory) model.getFactory();
    int beamSize = 3;
    POSContextGenerator cg = factory.getPOSContextGenerator(beamSize);
    SequenceValidator<String> validator = factory.getSequenceValidator();
    MaxentModel m = model.getPosModel();
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    String[] sequence = in.readLine().split(" ");

    int size = beamSize;
    Queue<Sequence> prev = new PriorityQueue<>(size);
    Queue<Sequence> next = new PriorityQueue<>(size);
    Queue<Sequence> tmp;
    prev.add(new Sequence());
    double[] probs = new double[m.getNumOutcomes()];
    for (int i = 0; i < sequence.length; i++) {
      int sz = StrictMath.min(size, prev.size());
      System.err.println("i=" + i + " prevsize=" + prev.size() + " sz=" + sz);
      for (int sc = 0; prev.size() > 0 && sc < sz; sc++) {
        Sequence top = prev.remove();
        List<String> tmpOutcomes = top.getOutcomes();
        String[] outcomes = tmpOutcomes.toArray(new String[tmpOutcomes.size()]);
        String[] contexts = cg.getContext(i, sequence, outcomes, null);
        double[] scores = m.eval(contexts, probs);
        double[] temp_scores = new double[scores.length];
        System.arraycopy(scores, 0, temp_scores, 0, scores.length);
        Arrays.sort(temp_scores);
        double min = temp_scores[StrictMath.max(0, scores.length - size)];
        System.err.println("  pop " + sc + " prior=[" + String.join(",", outcomes) + "] top=" + top.getScore() + " min=" + min);
        for (int p = 0; p < scores.length; p++) {
          if (scores[p] >= min) {
            String out = m.getOutcome(p);
            if (validator.validSequence(i, sequence, outcomes, out)) {
              Sequence ns = new Sequence(top, out, scores[p]);
              if (ns.getScore() > -100000) {
                next.add(ns);
                System.err.println("    add " + out + " p=" + scores[p] + " score=" + ns.getScore());
              }
            }
          }
        }
      }
      prev.clear();
      tmp = prev;
      prev = next;
      next = tmp;
    }
    int numSeq = StrictMath.min(3, prev.size());
    for (int seqIndex = 0; seqIndex < numSeq; seqIndex++) {
      Sequence s = prev.remove();
      System.err.println("FINAL " + s.getScore() + " " + String.join(" ", s.getOutcomes()));
    }
  }
}
