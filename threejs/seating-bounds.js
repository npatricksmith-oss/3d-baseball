import * as T from 'three'

// A single sphere around both foul lines includes the entire infield.
// Keep one draw per mesh, but test its separate runs against each camera.
// The local boxes are static. Only a change of world transform moves them.
export function useSectionBounds(mesh, boxes) {
  const matrix = new T.Matrix4()
  const world = boxes.map(box => box.clone())
  mesh.intersectsFrustum = function (frustum) {
    if (!matrix.equals(this.matrixWorld)) {
      matrix.copy(this.matrixWorld)
      for (let i = 0; i < boxes.length; i++) world[i].copy(boxes[i]).applyMatrix4(matrix)
    }
    for (const box of world) if (frustum.intersectsBox(box)) return true
    return false
  }
}
