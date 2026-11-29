// Só o que HTML e CSS não fazem: busca por texto e o atalho "/".
// Seleção, abas, filtros, tema, gaveta e menus são nativos.
const search = document.getElementById('search')

search.addEventListener('input', () => {
  const query = search.value.trim().toLowerCase()
  for (const row of document.querySelectorAll('[data-search]')) {
    row.hidden = !row.dataset.search.includes(query)
  }
})

addEventListener('keydown', (event) => {
  if (event.key === '/' && !event.target.matches('input, textarea')) {
    event.preventDefault()
    search.focus()
  }
})
