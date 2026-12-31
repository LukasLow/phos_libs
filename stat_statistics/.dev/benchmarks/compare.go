// Standalone Go standard library references. Inputs are small exact integers.
package main

import (
	"fmt"
	"math"
	"os"
	"runtime"
	"slices"
	"sort"
	"time"
)

func bench(name string, n, reps int, op func() float64) {
	var before, after runtime.MemStats
	want := op()
	runtime.ReadMemStats(&before)
	for range 100 {
		_ = op()
	}
	runtime.ReadMemStats(&after)
	for range 7 {
		start := time.Now()
		var digest float64
		for range reps {
			digest += op()
		}
		ns := time.Since(start).Nanoseconds()
		if math.Abs(digest/float64(reps)-want) > 1e-10*math.Max(1, math.Abs(want)) {
			panic(name)
		}
		fmt.Printf("%s %d %d %d %.2f %.2f %.17e\n", name, n, reps, ns, float64(after.Mallocs-before.Mallocs)/100, float64(after.TotalAlloc-before.TotalAlloc)/100, want)
	}
}

type state struct{ count, mean, m2, sum, min, max float64 }

func online(xs []float64) state {
	var result state
	for _, x := range xs {
		if math.IsNaN(x) || math.IsInf(x, 0) {
			panic("invalid")
		}
		if result.count == 0 || x < result.min {
			result.min = x
		}
		if result.count == 0 || x > result.max {
			result.max = x
		}
		result.count++
		result.sum += x
		delta := x - result.mean
		result.mean += delta / result.count
		result.m2 += delta * (x - result.mean)
	}
	return result
}

func sorted(xs []float64) []float64 {
	for _, x := range xs {
		if math.IsNaN(x) || math.IsInf(x, 0) {
			panic("invalid")
		}
	}
	result := slices.Clone(xs)
	slices.Sort(result)
	return result
}

func quantile(data []float64, p float64) float64 {
	pos := p * float64(len(data)-1)
	index := int(pos)
	return data[index] + (pos-float64(index))*(data[index+1]-data[index])
}

// Checked and compensated counterparts for the revision measurements.
type total struct{ high, low float64 }

func (s *total) add(x float64) {
	next := s.high + x
	if math.Abs(s.high) >= math.Abs(x) {
		s.low += (s.high - next) + x
	} else {
		s.low += (x - next) + s.high
	}
	s.high = next
}
func (s total) value() float64 { return s.high + s.low }

func weightedStable(xs, ws []float64) float64 {
	var maxW, origin float64
	for i, w := range ws {
		if math.IsInf(w, 0) || math.IsNaN(w) || w <= 0 || math.IsNaN(xs[i]) || math.IsInf(xs[i], 0) {
			panic("input")
		}
		if w > maxW {
			maxW = w
			origin = xs[i]
		}
	}
	_, exp := math.Frexp(maxW)
	scale := math.Ldexp(1, exp-1)
	var mass, pairs, direct, shifted, pop, sample total
	for i, x := range xs {
		w := ws[i] / scale
		pairs.add(w * mass.value())
		mass.add(w)
		product := w * x
		direct.add(product)
		direct.add(math.FMA(w, x, -product))
		shifted.add((x - origin) * w)
	}
	size := mass.value()
	offset := shifted.value() / size
	divisor := 2 * pairs.value() / size
	for i, x := range xs {
		w := ws[i] / scale
		delta := (x - origin) - offset
		pop.add((delta * w / size) * delta)
		if w <= divisor {
			sample.add(delta * (w / divisor) * delta)
		} else {
			sample.add((delta * w / divisor) * delta)
		}
	}
	return (direct.value()/size - 1e12) + pop.value() + sample.value()
}

func center(xs []float64) (float64, float64, float64) {
	lo, hi := xs[0], xs[0]
	for _, x := range xs {
		if math.IsInf(x, 0) || math.IsNaN(x) {
			panic("invalid")
		}
		if x < lo {
			lo = x
		}
		if x > hi {
			hi = x
		}
	}
	mid := lo*0.5 + hi*0.5
	scale := math.Max(hi-mid, mid-lo)
	var sum total
	for _, x := range xs {
		sum.add((x - mid) / scale)
	}
	return mid, scale, sum.value() / float64(len(xs))
}

func pearsonStable(xs, ys []float64) float64 {
	a, b, c := center(xs)
	d, e, f := center(ys)
	var xx, xy, yy total
	for i, x := range xs {
		dx := (x-a)/b - c
		dy := (ys[i]-d)/e - f
		xx.add(dx * dx)
		xy.add(dx * dy)
		yy.add(dy * dy)
	}
	return xy.value() / math.Sqrt(xx.value()*yy.value())
}

func revision() {
	central := []float64{0.125, 0.25, 0.3125, 0.375, 0.4375, 0.5625, 0.625, 0.75}
	var tails []float64
	for _, k := range []int{6, 9, 12, 16, 20, 32, 45, 52} {
		tails = append(tails, math.Ldexp(1, -k))
	}
	for _, group := range []struct {
		name string
		ps   []float64
	}{{"central", central}, {"tails", tails}} {
		bench(group.name, len(group.ps), 100, func() float64 {
			var result float64
			for _, p := range group.ps {
				result += math.Sqrt2 * math.Erfinv(2*p-1)
			}
			return result
		})
	}
	for _, n := range []int{128, 32768} {
		xs, ys := make([]float64, n), make([]float64, n)
		for i := range xs {
			xs[i] = float64(i*73%997) + 1e12
			ys[i] = float64(1 + i%5)
		}
		reps := 131072 / n
		bench("weighted-stable", n, reps, func() float64 { return weightedStable(xs, ys) })
		bench("pearson-stable", n, reps, func() float64 { return pearsonStable(xs, ys) })
		for _, w := range []int{3, n / 2} {
			name := "width-3"
			if w != 3 {
				name = "half-width"
			}
			bench(name, n, reps, func() float64 {
				out := make([]float64, n-w+1)
				// Integer observations. Remove the offset to sum exactly.
				var sum, digest float64
				for i, x := range xs {
					sum += x - 1e12
					if i >= w {
						sum -= xs[i-w] - 1e12
					}
					if i >= w-1 {
						out[i-w+1] = 1e12 + sum/float64(w)
					}
				}
				for _, v := range out {
					digest += v - 1e12
				}
				return digest
			})
		}
	}
}

func windows() {
	for _, n := range []int{256, 512, 1024, 2048} {
		widths := []int{n / 2}
		if n == 2048 {
			widths = append(widths, 4, 16, 64, 256, 512)
		}
		for _, width := range widths {
			for _, name := range []string{"overflow", "control"} {
				unit := math.Ldexp(1, 1023)
				if name == "control" {
					if n != 2048 || (width != 4 && width != n/2) {
						continue
					}
					unit = 1
				}
				xs := make([]float64, n)
				for i := range xs {
					xs[i] = unit
					if i%2 == 1 {
						xs[i] *= 0.5
					}
				}
				// Powers of two and an even width make this rescaling exact.
				bench(fmt.Sprintf("%s-%d", name, width), n, 32, func() float64 {
					out := make([]float64, n-width+1)
					var sum, digest float64
					for i, x := range xs {
						if i >= width {
							sum -= xs[i-width] / unit
						}
						sum += x / unit
						if i >= width-1 {
							out[i-width+1] = sum / float64(width) * unit
						}
					}
					for _, v := range out {
						digest += v / unit
					}
					return digest
				})
			}
		}
	}
}

func main() {
	if len(os.Args) > 1 && os.Args[1] == "windows" {
		windows()
		return
	}
	if len(os.Args) > 1 && os.Args[1] == "revision" {
		revision()
		return
	}
	for _, n := range []int{0, 128, 32768} {
		xs, ys := make([]float64, n), make([]float64, n)
		for i := range xs {
			xs[i] = float64((i*73+19)%997) - 500
			ys[i] = float64(1 + i%5)
		}
		reps := 10000
		if n > 0 {
			reps = 131072 / n
		}
		bench("batch", n, reps, func() float64 {
			if n == 0 {
				return -1
			}
			var mean, squares float64
			for _, x := range xs {
				mean += x
			}
			mean /= float64(n)
			for _, x := range xs {
				squares += (x - mean) * (x - mean)
			}
			return mean + squares/float64(n-1)
		})
		bench("online", n, reps, func() float64 {
			s := online(xs)
			if n == 0 {
				return -1
			}
			return s.mean + s.m2/(s.count-1)
		})
		a, b := online(xs[:n/2]), online(xs[n/2:])
		bench("merge", n, 20000, func() float64 {
			if n == 0 {
				return 0
			}
			diff := b.mean - a.mean
			return a.sum + b.sum + (a.m2+b.m2+diff*diff*a.count*b.count/float64(n))/float64(n-1)
		})
		bench("weighted", n, reps, func() float64 {
			if n == 0 {
				return -1
			}
			var total, mass, w2, m2 float64
			for i, x := range xs {
				w := ys[i]
				total += x * w
				mass += w
				w2 += w * w
			}
			mean := total / mass
			for i, x := range xs {
				m2 += ys[i] * (x - mean) * (x - mean)
			}
			return mean + m2/mass + m2/(mass-w2/mass)
		})
		bench("median", n, reps, func() float64 {
			if n == 0 {
				return -1
			}
			return quantile(sorted(xs), 0.5)
		})
		bench("quartiles", n, reps, func() float64 {
			if n == 0 {
				return -1
			}
			data := sorted(xs)
			return quantile(data, 0.5) + quantile(data, 0.75) - quantile(data, 0.25)
		})
		bench("modes", n, reps, func() float64 {
			if n == 0 {
				return -1
			}
			data := sorted(xs)
			best := 0
			var modes []float64
			for i := 0; i < n; {
				j := i + 1
				for j < n && data[i] == data[j] {
					j++
				}
				if j-i > best {
					best = j - i
					modes = modes[:0]
				}
				if j-i == best {
					modes = append(modes, data[i])
				}
				i = j
			}
			var sum float64
			for _, x := range modes {
				sum += x
			}
			return sum
		})
		bench("variance", n, reps, func() float64 {
			if n == 0 {
				return -1
			}
			var mean, squares float64
			for _, x := range xs {
				mean += x
			}
			mean /= float64(n)
			for _, x := range xs {
				squares += (x - mean) * (x - mean)
			}
			return squares / float64(n-1)
		})
		bench("regression", n, reps, func() float64 {
			if n == 0 {
				return -1
			}
			var sx, sy, xx, xy float64
			for i, x := range xs {
				sx += x
				sy += ys[i]
				xx += x * x
				xy += x * ys[i]
			}
			size := float64(n)
			slope := (size*xy - sx*sy) / (size*xx - sx*sx)
			return slope + (sy-slope*sx)/size
		})
		bench("pearson", n, reps, func() float64 {
			if n == 0 {
				return -2
			}
			var xx, xy, yy, sx, sy float64
			for i, x := range xs {
				y := ys[i]
				xx += x * x
				xy += x * y
				yy += y * y
				sx += x
				sy += y
			}
			size := float64(n)
			return (size*xy - sx*sy) / math.Sqrt((size*xx-sx*sx)*(size*yy-sy*sy))
		})
		bench("histogram", n, reps, func() float64 {
			edges := []float64{-250, 0, 250}
			bins := make([]int, len(edges)+1)
			for _, x := range xs {
				bins[sort.Search(len(edges), func(i int) bool { return edges[i] > x })]++
			}
			return float64(bins[1] + 2*bins[2] + 3*bins[3])
		})
		bench("rolling", n, reps, func() float64 {
			if n < 16 {
				return -1
			}
			out := make([]float64, n-15)
			var total, digest float64
			for i, x := range xs {
				total += x
				if i >= 16 {
					total -= xs[i-16]
				}
				if i >= 15 {
					out[i-15] = total / 16
				}
			}
			for _, x := range out {
				digest += x
			}
			return digest
		})
	}
	bench("pdf", 1, 2000, func() float64 { return math.Exp(-0.5*1.25*1.25) / math.Sqrt(2*math.Pi) })
	bench("cdf", 1, 2000, func() float64 { return 0.5 * math.Erfc(-1.25/math.Sqrt2) })
	uniforms := []float64{0.001, 0.1, 0.25, 0.5, 0.95}
	bench("samples", len(uniforms), 100, func() float64 {
		draws := make([]float64, len(uniforms))
		for i, p := range uniforms {
			draws[i] = math.Sqrt2 * math.Erfinv(2*p-1)
		}
		var sum float64
		for _, draw := range draws {
			sum += draw
		}
		return sum
	})
	bench("inverse", 1, 200, func() float64 { return math.Sqrt2 * math.Erfinv(0.8) })
}
