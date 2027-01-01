# Messreihen mit `stats` auswerten

```phos
import "phos_libs":stat_statistics as stats

def main():
    result := stats:summarize([1.0, 2.0, 3.0]) || stats:Summary(0, 0.0, None)
    print(result.mean)
    print(result.sample_variance)
    print(stats:summarize([]))
    cancelled := stats:summarize([10000000000000000.0, 1.0, -10000000000000000.0]) || stats:Summary(0, 0.0, None)
    print(cancelled.mean)
```

## Inkrementelle Auswertung (Alpha)

```phos
from "phos_libs":stat_statistics import accumulator, push, finish

def main():
    state := accumulator()
    print(finish(state))
    print(push(state!mut, 1.0))
    print(finish(state))
    print(push(state!mut, 2.0))
    print(push(state!mut, 3.0))
    print(finish(state))
```

## Teilreihen, Gewichte und Rangwerte (Alpha-Entwurf)

```phos
import "phos_libs":stat_statistics as stats

def main():
    left := stats:accumulator()
    right := stats:accumulator()
    _ := stats:push(left!mut, 1.0)
    _ := stats:push(right!mut, 3.0)
    match stats:merge(left, right):
        Ok(state): print(state.count, left.count, right.count)
        Err(error): print(error)
    data := [3.0, 1.0, 2.0]
    print(stats:weighted(data, [1.0, 1.0, 0.0]))
    print(stats:median(data), stats:quantile(data, 0.25))
    print(stats:variance(data, None, 1))
    print(stats:variance(data, Some(2.0), 0))
    print(stats:histogram(data, [2.0, 3.0]))
    print(stats:moving_mean(data, 2))
    print(stats:quantile(data, 1.1))
    print(data)
```

## Wertepaar und Normalverteilung (Alpha-Entwurf)

```phos
import "phos_libs":stat_statistics as stats

def main():
    xs := [1.0, 2.0, 3.0]
    ys := [3.0, 5.0, 7.0]
    print(stats:linear_regression(xs, ys))
    print(stats:correlation(xs, ys))
    print(stats:covariance(xs, ys, 1))
    dist := stats:NormalDist(10.0, 2.0)
    print(stats:cdf(dist, 10.0))
    print(stats:samples(dist, [0.5]))
    print(stats:inv_cdf(dist, 0.0))
```
