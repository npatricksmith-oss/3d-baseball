// At each knot only the neighbours on either side enter a smoothness
// constraint. Keep those bands of the normal equations and factor them
// in place. Each solve works on one arm over a single swing.
// Each target adds JᵀJ and Jᵀerror (scaled by inverse variance).
// a[row * band + offset] stores A[row, row - offset]. Positive
// damping on every angle makes the matrix positive definite.
export function corrections(count, width) {
  const size = count * width,
    band = width * 3
  const a = new Float64Array(size * band),
    b = new Float64Array(size)
  return {
    clear() {
      a.fill(0)
      b.fill(0)
    },
    target(i, err, w) {
      a[i * band] += w
      b[i] += w * err
    },
    // Same two differences for one scalar, repeated at each knot.
    path(i, v, acc, w, u) {
      a[i * band] += w + u
      a[(i - width) * band] += w + 4 * u
      a[i * band + width] -= w + 2 * u
      b[i] -= w * v + u * acc
      b[i - width] += w * v + 2 * u * acc
      if (u) {
        a[(i - width) * band + width] -= 2 * u
        a[(i - 2 * width) * band] += u
        a[i * band + 2 * width] += u
        b[i - 2 * width] -= u * acc
      }
    },
    point(i, grad, err, w) {
      for (let j = 0; j < grad.length; j++) {
        const g = grad[j]
        b[i + j] += w * g.dot(err)
        for (let k = 0; k <= j; k++) a[(i + j) * band + j - k] += w * g.dot(grad[k])
      }
    },
    plane(i, grad, normal, err, w) {
      for (let j = 0; j < width; j++) {
        const g = w * grad[j].dot(normal)
        b[i + j] += g * err
        for (let k = 0; k <= j; k++) a[(i + j) * band + j - k] += g * grad[k].dot(normal)
      }
    },
    change(i, grad, prev, err, w, first) {
      // First and second differences on successive vectors.
      const middle = prev.map((v) => v.clone().multiplyScalar(first ? -2 : -1))
      if (first) this.point(i - 2 * width, first.concat(middle, grad), err, w)
      else this.point(i - width, middle.concat(grad), err, w)
    },
    // Banded Cholesky followed by back substitution, in place.
    solve() {
      for (let i = 0; i < size; i++) {
        const row = i * band
        for (let j = Math.max(i - band + 1, 0); j <= i; j++) {
          const col = j * band
          let r = a[row + i - j]
          for (let k = Math.max(i - band + 1, 0); k < j; k++) r -= a[row + i - k] * a[col + j - k]
          if (j === i) a[row] = Math.sqrt(r)
          else {
            a[row + i - j] = r / a[col]
            b[i] -= a[row + i - j] * b[j]
          }
        }
        b[i] /= a[row]
      }
      for (let i = size - 1; i >= 0; i--) {
        for (let j = i + 1; j < Math.min(i + band, size); j++) b[i] -= a[j * band + j - i] * b[j]
        b[i] /= a[i * band]
      }
      return b
    },
  }
}
