// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.util.*;

/** Parse post-preprocessing block.properties into loader-independent rules.
 * Resolve once when the registry is ready. No string work during terrain builds. */
public final class MaterialRules {
    private record Rule(int id, Map<String,Set<String>> conditions) {}
    private final Map<String,List<Rule>> rules=new HashMap<>();
    public MaterialRules(List<String> lines) {
        for(String source:lines) {
            String line=source.split("#",2)[0].trim();
            if (!line.startsWith("block.") || !line.contains("=")) continue;
            String[] entry=line.split("=",2);
            int id=Integer.parseInt(entry[0].substring(6).trim());
            if(id<0 || id>65535)throw new IllegalArgumentException("material ID outside uint16: "+id);
            for(String target:entry[1].trim().split("\\s+")){
                if(target.isEmpty())continue;
                String[] parts=target.split(":");
                int start=parts.length>1 && !parts[1].contains("=")?2:1;
                String key=start==1?"minecraft:"+parts[0]:parts[0]+":"+parts[1];
                Map<String,Set<String>> conditions=new HashMap<>();
                boolean valid=true;
                for(int k=start;k<parts.length;k++){
                    String[] predicate=parts[k].split("=",2);
                    if(predicate.length!=2 || predicate[0].isEmpty() || predicate[1].isEmpty()){
                        valid=false;break;
                    }
                    conditions.put(predicate[0],new HashSet<>(Arrays.asList(predicate[1].split(","))));
                }
                if(valid)rules.computeIfAbsent(key,ignored->new ArrayList<>()).add(new Rule(id,conditions));
            }
        }
    }
    public int resolve(String name,Map<String,String> state) {
        var options=rules.get(name);
        if(options==null)return 0;
        check:for(var rule:options){
            for(var term:rule.conditions.entrySet())
                if(!term.getValue().contains(state.get(term.getKey())))continue check;
            return rule.id;
        }
        return 0;
    }
}
